//! The Compact desktop window owns this loopback listener and its private UI state.
use super::*;
use axum::Extension;
use rust_embed::RustEmbed;

mod ui_state;

#[derive(RustEmbed)]
#[folder = "../clients/freehand/web"]
struct Workbench;

pub async fn start_desktop(hub: Arc<Hub>) -> Result<WebServer> {
    let config = Config {
        bind: ([127, 0, 0, 1], 0).into(),
        ..Default::default()
    };
    start_with(hub, config, router).await
}

fn router(shared: Arc<Shared>) -> Router {
    let store = Arc::new(ui_state::Store::new(
        shared.hub.config_root().join("freehand-ui.sqlite3"),
    ));
    session_routes()
        .route(
            "/api/login",
            post(webview_login).layer(DefaultBodyLimit::max(LOGIN_BODY_LIMIT)),
        )
        .route("/api/logout", post(webview_logout))
        .route(
            "/api/workbench/state",
            get(read_ui)
                .post(write_ui)
                .layer(DefaultBodyLimit::max(24 * 1024 * 1024)),
        )
        .route("/api/document", get(document))
        .fallback(get(compact_file))
        .layer(Extension(store))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&shared),
            compact_gate,
        ))
        .with_state(shared)
}

// WebKit does not accept Secure cookies over HTTP, including on its private loopback origin.
async fn webview_login(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Json(body): Json<LoginBody>,
) -> Response {
    exchange_token(&shared, peer, body, false)
}

async fn webview_logout(State(shared): State<Arc<Shared>>, headers: HeaderMap) -> Response {
    with_cookie(StatusCode::NO_CONTENT, &shared.auth.logout(&headers, false))
}

async fn compact_gate(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    let host = shared.hosts.first().to_owned();
    // The private WebView opens this exact address. Preview frames use a different hostname.
    if request
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        != Some(host.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = gate(State(shared), request, next).await;
    let headers = response.headers_mut();
    let pdf = headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/pdf");
    let ancestors = if pdf { "'self'" } else { "'none'" };
    let hashes = assets::inline_script_sources();
    let policy = format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval' {hashes}; \
        style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; \
        connect-src 'self' ws://{host}; base-uri 'none'; form-action 'none'; \
        frame-src 'self' http://localhost:* https://localhost:*; frame-ancestors {ancestors}; object-src 'none'"
    );
    if let Ok(value) = HeaderValue::from_str(&policy) {
        headers.insert(header::CONTENT_SECURITY_POLICY, value);
    }
    if pdf {
        headers.insert(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("SAMEORIGIN"),
        );
    }
    response
}

async fn compact_file(uri: axum::http::Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let asset = if matches!(path, "dusk" | "dusk/") {
        assets::get("/")
    } else if let Some(relative) = path.strip_prefix("dusk/") {
        assets::get(relative)
    } else {
        let path = if path.is_empty() { "index.html" } else { path };
        Workbench::get(path)
            .map(|file| assets::Asset {
                body: file.data.into_owned(),
                content_type: if path.ends_with(".txt") {
                    "text/plain; charset=utf-8"
                } else {
                    assets::content_type(path)
                },
            })
            .or_else(|| assets::get(path))
    };
    serve_asset(asset)
}

async fn read_ui(
    State(shared): State<Arc<Shared>>,
    Extension(ui): Extension<Arc<ui_state::Store>>,
    headers: HeaderMap,
) -> Response {
    if !shared.auth.signed_in(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match ui.read().await {
        Ok(values) => Json(values).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn write_ui(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    Extension(ui): Extension<Arc<ui_state::Store>>,
    Json(patch): Json<ui_state::Patch>,
) -> Response {
    if !shared.auth.signed_in(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match ui.patch(patch).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error":error.to_string()})),
        )
            .into_response(),
    }
}

async fn document(
    State(shared): State<Arc<Shared>>,
    headers: HeaderMap,
    Query(query): Query<OutputQuery>,
) -> Response {
    if !shared.auth.signed_in(&headers) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match outputs::read_pdf(&shared.hub, &query.path).await {
        Some(bytes) => ([(header::CONTENT_TYPE, "application/pdf")], bytes).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

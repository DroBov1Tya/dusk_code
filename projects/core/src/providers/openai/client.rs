//! The OpenAI-compatible HTTP client: the model catalogue and the streamed completion.

use std::{collections::BTreeMap, time::Duration};

use anyhow::{Result, bail, ensure};
use reqwest::{
    Client, RequestBuilder, StatusCode, Url,
    header::{ACCEPT, AUTHORIZATION, HeaderValue},
};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    config::{Effort, ProviderConfig, ProviderKind},
    providers::{
        account::limits::{Account, Headers},
        errors::{ProviderErrorKind, RefusedEffort, UnsupportedEffort, UnsupportedPictures},
        registry::Model,
        request::{ChatMessage, ChatRequest},
        transport::http,
    },
};

use dusk_protocol::model::CheckFailure;

use super::{
    request::CompletionRequest,
    stream::{self, CompletionStream},
};

const MAX_CATALOGUE_BYTES: usize = 4 * 1024 * 1024;
const CATALOGUE_TIMEOUT: Duration = Duration::from_secs(30);
pub struct OpenAiCompatible {
    client: Client,
    models_url: Url,
    completions_url: Url,
    authorization: Option<HeaderValue>,
    /// OpenAI itself takes `max_completion_tokens`; its reasoning models refuse `max_tokens`.
    completion_tokens: bool,
    account: Account,
}

#[derive(Deserialize)]
struct ModelCatalogue {
    data: Vec<ModelEntry>,
}

#[derive(Deserialize)]
struct ModelEntry {
    id: String,
    /// The sizes, read by `window` and `output`: servers name them differently, send
    /// several of them, or send them as text, and none of that may lose the catalogue.
    #[serde(flatten)]
    fields: serde_json::Map<String, Value>,
}

/// Where servers put a model's window, the input limit first: LiteLLM, OpenRouter,
/// Together and Moonshot (`context_length`), Groq (`context_window`), Mistral and LM
/// Studio's own API (`max_context_length`), vLLM (`max_model_len`). OpenAI omits it.
const WINDOW_FIELDS: [&str; 5] = [
    "max_input_tokens",
    "context_length",
    "context_window",
    "max_context_length",
    "max_model_len",
];

impl ModelEntry {
    fn window(&self) -> Option<u64> {
        WINDOW_FIELDS.iter().find_map(|name| self.tokens(name))
    }

    fn output(&self) -> Option<u64> {
        self.tokens("max_output_tokens")
    }

    fn tokens(&self, name: &str) -> Option<u64> {
        let value = self.fields.get(name)?;
        let tokens = match value {
            Value::String(text) => text.trim().parse().ok(),
            // Some send `131072.0`.
            value => value.as_u64().or_else(|| {
                value
                    .as_f64()
                    .filter(|n| n.fract() == 0.0 && *n >= 1.0)
                    .map(|n| n as u64)
            }),
        };
        tokens.filter(|tokens| *tokens > 0)
    }
}

impl OpenAiCompatible {
    pub fn new(config: &ProviderConfig) -> Result<Self> {
        let base_url = http::base_url(&config.base_url, config.allow_http)?;
        let authorization = http::sensitive_header(&config.api_key.0, "Bearer ")?;
        let client = http::client()?;
        Ok(Self {
            client,
            models_url: http::endpoint(&base_url, &["models"])?,
            completions_url: http::endpoint(&base_url, &["chat", "completions"])?,
            authorization,
            completion_tokens: matches!(config.kind, ProviderKind::OpenAi),
            account: Account::of(config),
        })
    }

    pub async fn list_models(&self) -> Result<Vec<Model>> {
        // Do not retain reqwest errors or response bodies in error chains: either
        // can contain endpoint input or values echoed by an upstream server.
        let response = self
            .with_authorization(self.client.get(self.models_url.clone()))
            .header(ACCEPT, "application/json")
            .timeout(CATALOGUE_TIMEOUT)
            .send()
            .await
            .map_err(|_| {
                http::check_failed(CheckFailure::Unreachable, "provider model request failed")
            })?;
        self.account.note(Headers::OpenAi, response.headers());
        if !response.status().is_success() {
            return Err(http::catalogue_refused(response.status()));
        }
        let bytes = crate::net::read_limited(response, MAX_CATALOGUE_BYTES)
            .await
            .map_err(|error| error.about("provider model catalogue"))?;
        let catalogue: ModelCatalogue = serde_json::from_slice(&bytes).map_err(|_| {
            http::check_failed(
                CheckFailure::NotCompatible,
                "invalid provider model catalogue JSON",
            )
        })?;
        let mut models = BTreeMap::new();
        for model in catalogue.data {
            http::check_model_id(&model.id)?;
            let sizes = (model.window(), model.output());
            models.insert(model.id, sizes);
        }
        Ok(http::models(models))
    }

    pub async fn stream_chat(&self, request: ChatRequest<'_>) -> Result<CompletionStream> {
        let effort = request.effort;
        let effort_off = effort == Some(Effort::Off);
        let has_pictures = request
            .messages
            .iter()
            .any(|message| matches!(message, ChatMessage::UserWithPictures { .. }));
        let model = request.model.to_owned();
        let request = CompletionRequest::new(request, self.completion_tokens);
        let response = self
            .with_authorization(self.client.post(self.completions_url.clone()))
            .header(ACCEPT, http::EVENT_STREAM)
            .json(&request)
            .send()
            .await
            .map_err(http::unsent)?;
        self.account.note(Headers::OpenAi, response.headers());
        let status = response.status();
        if !status.is_success() {
            // A limit or a spent plan: the provider's own words say which, as does a used-up
            // window it reported.
            let (failure, body) = http::refused_with_body(response, "completion").await;
            if matches!(status.as_u16(), 402 | 429) {
                bail!(self.account.explain(failure));
            }
            // A 400 whose words say the context is past the window is that, pictures or not.
            let past_window = failure.kind == ProviderErrorKind::TooLong
                && status != StatusCode::PAYLOAD_TOO_LARGE;
            if failure.kind.is_retryable() || past_window {
                bail!(failure);
            }
            if has_pictures && matches!(status.as_u16(), 400 | 413 | 415 | 422) {
                bail!(UnsupportedPictures);
            }
            if effort.is_some() && matches!(status.as_u16(), 400 | 422) {
                let error = body.as_ref().and_then(|body| body.get("error"));
                if error.is_some_and(error_rejects_effort) {
                    if effort_off {
                        bail!(UnsupportedEffort);
                    }
                    bail!(RefusedEffort(failure.into()));
                }
            }
            bail!(failure);
        }
        ensure!(
            http::is_event_stream(&response),
            "provider did not return a stream"
        );
        Ok(stream::stream(response, effort, model))
    }

    fn with_authorization(&self, request: RequestBuilder) -> RequestBuilder {
        match &self.authorization {
            Some(value) => request.header(AUTHORIZATION, value.clone()),
            None => request,
        }
    }
}

/// Only an explicit unsupported parameter/value verdict qualifies. Authentication,
/// generic invalid requests, network failures and server errors never change settings
/// and never drop the effort.
pub fn error_rejects_effort(error: &Value) -> bool {
    let parameter = error
        .get("param")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let code = error
        .get("code")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let identifies_effort = parameter == "reasoning_effort" || message.contains("reasoning_effort");
    let explicit = matches!(
        code,
        "unsupported_parameter" | "unsupported_value" | "invalid_enum_value"
    ) || [
        "not supported",
        "does not support",
        "unsupported",
        "must be one of",
        "supported values",
    ]
    .iter()
    .any(|phrase| message.contains(phrase));
    identifies_effort && explicit
}

#[cfg(test)]
mod tests {
    use super::ModelCatalogue;

    #[test]
    fn catalogue_keeps_the_advertised_output_budget() {
        let catalogue: ModelCatalogue = serde_json::from_str(
            r#"{"data":[
            {"id":"reasoning","max_input_tokens":262144,"max_output_tokens":262144},
            {"id":"plain"},
            {"id":"null","max_output_tokens":null},
            {"id":"zero","max_output_tokens":0},
            {"id":"negative","max_output_tokens":-1},
            {"id":"unknown","max_output_tokens":"unknown"},
            {"id":"object","max_output_tokens":{"maximum":8192}}
        ]}"#,
        )
        .unwrap();
        assert_eq!(catalogue.data[0].output(), Some(262144));
        assert!(
            catalogue.data[1..]
                .iter()
                .all(|model| model.output().is_none())
        );
    }

    /// Model lists as each server sends them, cut to the fields that matter.
    #[test]
    fn catalogue_reads_the_window_wherever_a_server_puts_it() {
        let catalogue: ModelCatalogue = serde_json::from_str(
            r#"{"data":[
            {"id":"gpt-4.1","object":"model","created":1744316542,"owned_by":"system"},
            {"id":"google/gemini-2.5-pro","context_length":1048576,
             "top_provider":{"context_length":1048576,"max_completion_tokens":65536}},
            {"id":"llama-3.3-70b-versatile","object":"model","context_window":131072},
            {"id":"Qwen/Qwen3-Coder-30B","object":"model","max_model_len":65536},
            {"id":"mistral-large-latest","max_context_length":131072},
            {"id":"both","max_input_tokens":272000,"context_length":400000},
            {"id":"text","context_length":"200000"},
            {"id":"float","context_length":131072.0},
            {"id":"nothing","context_length":null}
        ]}"#,
        )
        .unwrap();
        let windows: Vec<_> = catalogue
            .data
            .iter()
            .map(|model| (model.id.as_str(), model.window()))
            .collect();
        assert_eq!(
            windows,
            [
                ("gpt-4.1", None),
                ("google/gemini-2.5-pro", Some(1_048_576)),
                ("llama-3.3-70b-versatile", Some(131_072)),
                ("Qwen/Qwen3-Coder-30B", Some(65_536)),
                ("mistral-large-latest", Some(131_072)),
                ("both", Some(272_000)),
                ("text", Some(200_000)),
                ("float", Some(131_072)),
                ("nothing", None),
            ]
        );
    }
}

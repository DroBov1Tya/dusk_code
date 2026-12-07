//! Raw log files under `logs/` beside the config: `core.log` for the core and the
//! libraries it uses, and one named by the client, such as `tui.log`, for its own events. Each
//! line is plain text: time, level, source and message. `DUSKCODE_LOG` sets what is
//! written the way `RUST_LOG` does, `info` when unset. A file over `MAX_BYTES` at start
//! is kept as `.1` and a new one begun. Secrets never reach the logs: the config and
//! every error that could quote one are redacted before they are logged, and every line
//! goes out with the keys and tokens in it hidden (`mask`).
//!
//! With `logging.enabled` off, nothing is written; the switch silences a running process
//! at once.

use std::{
    fs::{self, File, OpenOptions},
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

mod mask;

use anyhow::{Context, Result};
use tracing_subscriber::{
    EnvFilter, Layer, filter::filter_fn, fmt, layer::SubscriberExt, util::SubscriberInitExt,
};

use crate::{
    config::Config,
    init::{create_private_dir, files::open_no_follow, paths::Paths},
};
use mask::MaskedWriter;

const MAX_BYTES: u64 = 10 * 1024 * 1024;
const LEVEL_VARIABLE: &str = "DUSKCODE_LOG";

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Silences or resumes every log of this process. One that started with
/// logging off has nothing to resume until it starts again.
pub fn set_enabled(enabled: bool) {
    ENABLED.store(enabled, Ordering::Relaxed);
}

fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// What a process is to the core it logs for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogRole {
    /// Runs the core: writes `core.log` too.
    Owner,
    /// Attached to a core another process runs, which writes `core.log`.
    Attached,
}

/// Starts writing the logs of this process, as the config file has them. Events whose
/// target is `client`, the client's crate name, go to `<file>.log`; the rest go to
/// `core.log` for the owner and nowhere for an attached client.
pub fn init(paths: &Paths, client: &'static str, file: &str, role: LogRole) -> Result<()> {
    let logging = Config::load_from(paths.config_file())
        .map(|config| config.logging().clone())
        .unwrap_or_default();
    set_enabled(logging.enabled);
    if !logging.enabled {
        return Ok(());
    }
    let directory = paths.logs_dir();
    create_private_dir(&directory)?;
    let core = match role {
        LogRole::Owner => Some(open(&directory.join("core.log"))?),
        LogRole::Attached => None,
    };
    let own = open(&directory.join(format!("{file}.log")))?;
    let is_client =
        move |target: &str| target == client || target.starts_with(&format!("{client}::"));
    let level = EnvFilter::try_from_env(LEVEL_VARIABLE)
        .unwrap_or_else(|_| EnvFilter::new("info"))
        // rmcp writes OAuth codes and tokens at debug.
        .add_directive(
            "rmcp::transport::auth=info"
                .parse()
                .expect("a valid directive"),
        );
    tracing_subscriber::registry()
        .with(level)
        .with(core.map(|core| {
            fmt::layer()
                .with_ansi(false)
                .with_writer(Mutex::new(MaskedWriter(core)))
                .with_filter(filter_fn(move |meta| {
                    enabled() && !is_client(meta.target())
                }))
        }))
        .with(
            fmt::layer()
                .with_ansi(false)
                .with_writer(Mutex::new(MaskedWriter(own)))
                .with_filter(filter_fn(move |meta| enabled() && is_client(meta.target()))),
        )
        .try_init()
        .context("logs are already set up")?;
    if logging.old_traces {
        tracing::warn!(
            "logging.traces in config.yml is ignored: Dusk Code sends no telemetry; a plugin can"
        );
    }
    Ok(())
}

/// The log file to append to, private to the user, the old one set aside when large.
fn open(path: &Path) -> Result<File> {
    if fs::metadata(path).is_ok_and(|metadata| metadata.len() > MAX_BYTES) {
        fs::rename(path, path.with_extension("log.1"))
            .with_context(|| format!("cannot set aside {}", path.display()))?;
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    // A link planted at the log's path is not followed.
    open_no_follow(&mut options, path).with_context(|| format!("cannot open {}", path.display()))
}

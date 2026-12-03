//! The state database handle.

use std::{
    collections::{HashMap, VecDeque},
    io::ErrorKind,
    path::Path,
    sync::{Mutex, RwLock},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, ensure};
use sqlx::{
    ConnectOptions, Sqlite, SqlitePool, Transaction, migrate::Migrator,
    sqlite::SqliteConnectOptions,
};
use tracing::warn;

use super::legacy;

// A newer build may have added migrations this one does not know, as when a branch
// with a new table ran first. They only add, so this build still opens the database
// instead of refusing it.
static MIGRATOR: Migrator = {
    let mut migrator = sqlx::migrate!("src/state/db/migrations");
    migrator.ignore_missing = true;
    migrator
};

/// How long a write waits for the write of another app on the same file before it fails
/// with "database is locked". Set on every connection the pool makes.
const BUSY_TIMEOUT: Duration = Duration::from_secs(10);

/// How long opening tries to switch the file to the write-ahead log.
const WAL_SWITCH: Duration = Duration::from_secs(5);

// One connection, so the writes of this process never interleave: each one runs in its own
// transaction. The terminal and the desktop app are two processes on one file, each with
// such a connection, so the file is in WAL mode (a reader never blocks a writer), every
// transaction takes the write lock as it begins (`State::begin`), and a writer that finds
// the lock taken waits for `BUSY_TIMEOUT`.
pub struct State {
    pub pool: SqlitePool,
    /// Episodes per project, kept in memory so `recall` can tell, without a query, whether
    /// it has anything to say. Filled when the database is opened.
    pub(crate) episodes: RwLock<HashMap<String, u64>>,
    /// Calls, as (thread, call id), whose changes the ledger could not record; see
    /// `note_unwatched`. In memory: only the turn that made the call reads it.
    pub(crate) unwatched: Mutex<VecDeque<(String, String)>>,
}

impl State {
    /// Opens or creates the database. The caller owns the path.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_waiting(path, BUSY_TIMEOUT).await
    }

    /// `open` with a busy timeout of its own, so a test of a busy database is short.
    pub(crate) async fn open_waiting(path: impl AsRef<Path>, busy: Duration) -> Result<Self> {
        let path = path.as_ref();
        ensure!(!path.as_os_str().is_empty(), "state database path is empty");
        // Checked before connecting so opening an existing file never creates a replacement.
        let exists = match tokio::fs::metadata(path).await {
            Ok(metadata) => {
                ensure!(metadata.is_file(), "state database path is not a file");
                true
            }
            Err(error) if error.kind() == ErrorKind::NotFound => false,
            Err(error) => return Err(error).context("inspect state database path"),
        };
        if !exists {
            create_parent_dir(path).await?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(!exists)
            .foreign_keys(true)
            .busy_timeout(busy)
            .disable_statement_logging();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .context("open state database")?;
        // SQLite's migrator takes no lock of its own: two apps started together would
        // both apply the same migration, and the second would fail on what the first made.
        let setup = SetupLock::take(path).await?;
        check(&pool, path).await?;
        write_ahead(&pool).await?;
        if let Err(error) = migrate(&pool).await {
            // A newer build may have changed what this one cannot follow: say so.
            let newest_known = MIGRATOR.iter().map(|m| m.version).max().unwrap_or(0);
            let recorded = newest_recorded(&pool).await;
            pool.close().await;
            return Err(crate::release::mismatch::database(
                path,
                recorded,
                newest_known,
                error,
            ));
        }
        drop(setup);
        let state = Self {
            pool,
            episodes: RwLock::default(),
            unwatched: Mutex::default(),
        };
        state.load_episode_counts().await?;
        Ok(state)
    }

    /// A database that lives in this process alone and is gone with it: nothing of it
    /// reaches the disk. One connection that is never let go, since the database is that
    /// connection.
    pub async fn in_memory() -> Result<Self> {
        let options = SqliteConnectOptions::new()
            .in_memory(true)
            .foreign_keys(true)
            .disable_statement_logging();
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .min_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(options)
            .await
            .context("open a database in memory")?;
        MIGRATOR
            .run(&pool)
            .await
            .context("set up a database in memory")?;
        Ok(Self {
            pool,
            episodes: RwLock::default(),
            unwatched: Mutex::default(),
        })
    }

    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Begins a transaction that holds the write lock from its first moment. One begun
    /// with a plain `BEGIN` reads first and asks for the lock at its first write: when
    /// another app wrote meanwhile, SQLite refuses that at once with "database is locked",
    /// whatever the busy timeout. Begun this way it waits its turn instead.
    pub async fn begin(&self) -> sqlx::Result<Transaction<'static, Sqlite>> {
        begin(&self.pool).await
    }
}

/// See `State::begin`.
pub(crate) async fn begin(pool: &SqlitePool) -> sqlx::Result<Transaction<'static, Sqlite>> {
    pool.begin_with("BEGIN IMMEDIATE").await
}

/// Whether `error` is SQLite saying another connection holds the lock: SQLITE_BUSY and
/// its extended codes, whose low byte is 5.
pub fn is_busy(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<sqlx::Error>()
            .is_some_and(sqlx_is_busy)
    })
}

fn sqlx_is_busy(error: &sqlx::Error) -> bool {
    let code = error.as_database_error().and_then(|error| error.code());
    code.and_then(|code| code.parse::<i64>().ok())
        .is_some_and(|code| code & 0xff == 5)
}

/// Puts the file in WAL mode, which it then keeps. The switch needs the file to itself
/// for a moment and does not wait with the busy timeout, so it is tried for a while; an
/// app that is writing all that time leaves the file as it was until the next start.
async fn write_ahead(pool: &SqlitePool) -> Result<()> {
    let started = Instant::now();
    loop {
        let mode = sqlx::query_scalar::<_, String>("PRAGMA journal_mode = WAL")
            .fetch_one(pool)
            .await;
        match mode {
            Ok(mode) if mode.eq_ignore_ascii_case("wal") => return Ok(()),
            Ok(_) => {}
            Err(error) if sqlx_is_busy(&error) => {}
            Err(error) => return Err(error).context("set the state database's journal"),
        }
        if started.elapsed() > WAL_SWITCH {
            warn!("the state database is busy; it keeps its rollback journal until the next start");
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// A lock on a file beside the database, held while it is checked, converted and
/// migrated. The system lets it go with the process.
struct SetupLock {
    _file: std::fs::File,
}

impl SetupLock {
    async fn take(database: &Path) -> Result<Self> {
        let mut name = database.as_os_str().to_owned();
        name.push(".setup-lock");
        let taken = tokio::task::spawn_blocking(move || -> Result<std::fs::File> {
            let mut options = std::fs::OpenOptions::new();
            options.create(true).truncate(false).write(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let file = options
                .open(&name)
                .context("open the database setup lock")?;
            // Waits for an app that is migrating right now.
            file.lock().context("take the database setup lock")?;
            Ok(file)
        });
        let file = taken.await.context("the setup lock task stopped")??;
        Ok(Self { _file: file })
    }
}

/// Brings a database made by an older build up to this one's migrations.
async fn migrate(pool: &SqlitePool) -> Result<()> {
    legacy::convert(pool, &MIGRATOR).await?;
    legacy::convert_tasks(pool, &MIGRATOR).await?;
    legacy::convert_messages(pool, &MIGRATOR).await?;
    legacy::convert_jobs(pool, &MIGRATOR).await?;
    legacy::convert_unreleased(pool).await?;
    MIGRATOR.run(pool).await.context("migrate state database")?;
    Ok(())
}

/// The newest migration the database records, whichever build ran it.
async fn newest_recorded(pool: &SqlitePool) -> Option<i64> {
    sqlx::query_scalar::<_, Option<i64>>("SELECT MAX(version) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await
        .ok()
        .flatten()
}

/// Says plainly what is wrong with a file that cannot serve as the database, before any
/// step deeper down fails on it with a less helpful message.
async fn check(pool: &SqlitePool, path: &Path) -> Result<()> {
    let shown = path.display();
    sqlx::query("SELECT COUNT(*) FROM sqlite_master")
        .execute(pool)
        .await
        .with_context(|| format!("{shown} is damaged or not a dusk database"))?;
    // A write that is rolled back: SQLite opens a read-only file without a word.
    let mut transaction = begin(pool).await.context("begin the write check")?;
    sqlx::query("CREATE TABLE dusk_write_check (id INTEGER)")
        .execute(&mut *transaction)
        .await
        .with_context(|| format!("{shown} cannot be written"))?;
    transaction
        .rollback()
        .await
        .context("end the write check")?;
    Ok(())
}

pub fn timestamp_ms() -> Result<i64> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("system clock precedes Unix epoch")?;
    i64::try_from(elapsed.as_millis()).context("timestamp exceeds SQLite integer range")
}

async fn create_parent_dir(path: &Path) -> Result<()> {
    match path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        Some(parent) => tokio::fs::create_dir_all(parent)
            .await
            .context("create state database directory"),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn record(path: &Path, sql: String) {
        let state = State::open(path).await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&state.pool)
            .await
            .unwrap();
        state.close().await;
    }

    /// Migrations a newer build added only add, so this one still opens the database;
    /// one this build has that a newer build changed is told as a newer version's doing.
    #[tokio::test]
    async fn a_database_a_newer_build_changed_is_told_as_such() {
        let directory = crate::testing::temp_dir("state_newer");
        let path = directory.join("state.db");
        record(
            &path,
            "INSERT INTO _sqlx_migrations \
             (version, description, installed_on, success, checksum, execution_time) \
             VALUES (99999, 'later', CURRENT_TIMESTAMP, 1, X'00', 0)"
                .to_owned(),
        )
        .await;
        State::open(&path).await.unwrap().close().await;
        let newest = MIGRATOR.iter().map(|m| m.version).max().unwrap();
        record(
            &path,
            format!("UPDATE _sqlx_migrations SET checksum = X'00' WHERE version = {newest}"),
        )
        .await;
        let error = State::open(&path).await.err().unwrap();
        let mismatch = crate::release::mismatch::find(&error).unwrap();
        assert_eq!(mismatch.part, crate::release::mismatch::Part::Database);
        assert_eq!(
            mismatch.detail,
            format!(
                "migrate state database: migration {newest} was previously applied but has been \
                 modified"
            )
        );
        assert_eq!(
            mismatch.to_string(),
            format!(
                "Dusk Code {} cannot open its database {}: a newer version has changed it.",
                crate::release::update::VERSION,
                path.display()
            )
        );
    }
}

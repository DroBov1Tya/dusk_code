//! Preferences and unsent drafts shared by the user's windows, including windows on a new port.
use anyhow::{Result, ensure};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::{
    Connection, SqliteConnection, SqlitePool,
    sqlite::{SqliteConnectOptions, SqlitePoolOptions},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
use tokio::sync::OnceCell;

pub struct Store {
    path: PathBuf,
    pool: OnceCell<SqlitePool>,
}

#[derive(Deserialize)]
pub struct Patch {
    changes: BTreeMap<String, Value>,
    client: String,
    seq: i64,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            pool: OnceCell::new(),
        }
    }

    async fn pool(&self) -> Result<&SqlitePool> {
        self.pool.get_or_try_init(|| async {
            let mut file = tokio::fs::OpenOptions::new();
            file.write(true).create_new(true);
            #[cfg(unix)]
            file.mode(0o600);
            match file.open(&self.path).await {
                Ok(_) => (),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
                    ensure!(tokio::fs::symlink_metadata(&self.path).await?.is_file(), "invalid UI state file");
                }
                Err(err) => return Err(err.into()),
            }
            let pool = SqlitePoolOptions::new().max_connections(1)
                .connect_with(SqliteConnectOptions::new().filename(&self.path)).await?;
            sqlx::query("CREATE TABLE IF NOT EXISTS ui (key TEXT PRIMARY KEY, value TEXT NOT NULL)").execute(&pool).await?;
            sqlx::query("CREATE TABLE IF NOT EXISTS revision (client TEXT, key TEXT, seq INTEGER NOT NULL, updated INTEGER, PRIMARY KEY(client,key))")
                .execute(&pool).await?;
            import_previous(&pool, &self.path).await?;
            Ok(pool)
        }).await
    }

    pub async fn read(&self) -> Result<BTreeMap<String, String>> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key,value FROM ui")
            .fetch_all(self.pool().await?)
            .await?;
        Ok(rows.into_iter().collect())
    }

    pub async fn patch(&self, patch: Patch) -> Result<()> {
        ensure!(
            patch.seq > 0 && (1..=80).contains(&patch.client.len()) && patch.changes.len() <= 100,
            "invalid draft revision"
        );
        let mut tx = self.pool().await?.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("DELETE FROM revision WHERE updated < unixepoch()-2592000")
            .execute(&mut *tx)
            .await?;
        for (key, mut value) in patch.changes {
            ensure!(known_key(&key), "unknown preference");
            if let Value::Object(delta) = value {
                let old: Option<String> = sqlx::query_scalar("SELECT value FROM ui WHERE key=?")
                    .bind(&key)
                    .fetch_optional(&mut *tx)
                    .await?;
                let mut merged: Map<String, Value> = old
                    .as_deref()
                    .and_then(|s| serde_json::from_str(s).ok())
                    .unwrap_or_default();
                for (name, item) in delta {
                    ensure!(name.len() <= 8192, "draft key is too large");
                    if newer(
                        &mut tx,
                        &patch.client,
                        &format!("{key}\x1f{name}"),
                        patch.seq,
                    )
                    .await?
                    {
                        if item.is_null() {
                            merged.remove(&name);
                        } else {
                            merged.insert(name, item);
                        }
                    }
                }
                value = Value::String(serde_json::to_string(&merged)?);
            } else if !newer(&mut tx, &patch.client, &key, patch.seq).await? {
                continue;
            }
            if value.is_null() {
                sqlx::query("DELETE FROM ui WHERE key=?")
                    .bind(key)
                    .execute(&mut *tx)
                    .await?;
            } else {
                let text = value
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("invalid preference"))?;
                sqlx::query("INSERT OR REPLACE INTO ui VALUES(?,?)")
                    .bind(key)
                    .bind(text)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        let size: i64 =
            sqlx::query_scalar("SELECT coalesce(sum(length(cast(value AS blob))),0) FROM ui")
                .fetch_one(&mut *tx)
                .await?;
        ensure!(size <= 96_000_000, "Saved drafts exceed 96 MB.");
        tx.commit().await?;
        Ok(())
    }
}

fn known_key(key: &str) -> bool {
    key.len() <= 200
        && !key.contains(char::is_control)
        && (key.starts_with("compact.")
            || key.starts_with("dusk.chat.")
            || matches!(
                key,
                "dusk.theme"
                    | "dusk.workbench.models"
                    | "folded"
                    | "sectionsFolded"
                    | "next"
                    | "noside"
            ))
}

// Earlier Compact builds used <namespace>-ui.sqlite3 and the same namespace for preference keys.
// Only import our two-table schema, from an ordinary file in the application's config directory.
async fn import_previous(pool: &SqlitePool, path: &Path) -> Result<()> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let version: i64 = sqlx::query_scalar("PRAGMA user_version")
        .fetch_one(&mut *tx)
        .await?;
    if version != 0 {
        tx.commit().await?;
        return Ok(());
    }

    let mut entries =
        tokio::fs::read_dir(path.parent().expect("UI database has a directory")).await?;
    let mut imported = false;
    while let Some(entry) = entries.next_entry().await? {
        let name = entry.file_name();
        let Some(namespace) = name.to_str().and_then(|s| s.strip_suffix("-ui.sqlite3")) else {
            continue;
        };
        if entry.path() == path || namespace.is_empty() || !entry.file_type().await?.is_file() {
            continue;
        }
        let options = SqliteConnectOptions::new()
            .filename(entry.path())
            .read_only(true)
            .pragma("trusted_schema", "OFF");
        let mut old = SqliteConnection::connect_with(&options).await?;
        let tables: Vec<String> =
            sqlx::query_scalar("SELECT sql FROM sqlite_schema WHERE type='table' ORDER BY name")
                .fetch_all(&mut old)
                .await?;
        if tables
            != [
                "CREATE TABLE revision (client TEXT, key TEXT, seq INTEGER NOT NULL, updated INTEGER, PRIMARY KEY(client,key))",
                "CREATE TABLE ui (key TEXT PRIMARY KEY, value TEXT NOT NULL)",
            ]
        {
            continue;
        }
        ensure!(
            !imported,
            "Multiple previous UI databases found. Leave only the one to import in the config directory."
        );
        let prefix = format!("{namespace}.");
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT key,value FROM ui")
            .fetch_all(&mut old)
            .await?;
        for (key, value) in rows {
            let key = key
                .strip_prefix(&prefix)
                .map(|suffix| format!("compact.{suffix}"))
                .unwrap_or(key);
            if !known_key(&key) {
                continue;
            }
            sqlx::query("INSERT OR IGNORE INTO ui(key,value) VALUES(?,?)")
                .bind(key)
                .bind(value)
                .execute(&mut *tx)
                .await?;
        }
        imported = true;
    }
    // New windows generate fresh revision IDs. Never replay a deleted draft on the next launch.
    sqlx::query("PRAGMA user_version=1")
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

async fn newer(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    client: &str,
    key: &str,
    seq: i64,
) -> sqlx::Result<bool> {
    Ok(sqlx::query("INSERT INTO revision VALUES(?,?,?,unixepoch()) ON CONFLICT(client,key) DO UPDATE SET seq=excluded.seq,updated=excluded.updated WHERE excluded.seq>revision.seq")
        .bind(client).bind(key).bind(seq).execute(&mut **tx).await?.rows_affected() != 0)
}

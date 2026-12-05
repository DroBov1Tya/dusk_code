//! Compactions: summaries that replace the older messages of a thread in the model
//! context. The messages themselves are never removed.

use std::collections::HashMap;

use anyhow::{Context, Result, ensure};
use sqlx::{Row, sqlite::SqliteRow};

use super::{
    Message, State,
    messages::{decode_message, estimate_tokens, read_tokens},
};

pub use dusk_protocol::thread::Compaction;

impl State {
    pub async fn add_compaction(
        &self,
        thread_id: &str,
        through_sequence: u64,
        summary: &str,
    ) -> Result<Compaction> {
        ensure!(!summary.trim().is_empty(), "summary is empty");
        let row = sqlx::query(
            "INSERT INTO compactions (thread_id, through_sequence, summary, summary_tokens)
             VALUES (?, ?, ?, ?) RETURNING *",
        )
        .bind(thread_id)
        .bind(i64::try_from(through_sequence).context("sequence is too large")?)
        .bind(summary)
        .bind(i64::try_from(estimate_tokens(summary)).context("summary is too large")?)
        .fetch_one(&self.pool)
        .await
        .context("store compaction")?;
        decode_compaction(row)
    }

    /// How many times the thread's context was compacted.
    pub async fn compaction_count(&self, thread_id: &str) -> Result<u32> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM compactions WHERE thread_id = ?")
            .bind(thread_id)
            .fetch_one(&self.pool)
            .await
            .context("count compactions")?;
        Ok(u32::try_from(count).unwrap_or(u32::MAX))
    }

    /// The compaction the current context starts from.
    pub async fn latest_compaction(&self, thread_id: &str) -> Result<Option<Compaction>> {
        sqlx::query(
            "SELECT * FROM compactions WHERE thread_id = ?
             ORDER BY compaction_id DESC LIMIT 1",
        )
        .bind(thread_id)
        .fetch_optional(&self.pool)
        .await
        .context("load compaction")?
        .map(decode_compaction)
        .transpose()
    }

    /// The messages the model context holds after a summary that covers messages up to
    /// `after`: the system messages and everything newer.
    pub async fn context_messages(&self, thread_id: &str, after: u64) -> Result<Vec<Message>> {
        Ok(self.context_messages_sent(thread_id, after).await?.0)
    }

    /// `context_messages` with the files of the sources each message took to the model,
    /// by message ID, read in the same query.
    pub async fn context_messages_sent(
        &self,
        thread_id: &str,
        after: u64,
    ) -> Result<(Vec<Message>, HashMap<String, Vec<String>>)> {
        let rows = sqlx::query(
            "SELECT * FROM messages WHERE thread_id = ? AND ((role = 'system' AND from_job_id IS NULL) OR sequence > ?)
             ORDER BY sequence",
        )
        .bind(thread_id)
        .bind(i64::try_from(after).context("sequence is too large")?)
        .fetch_all(&self.pool)
        .await
        .context("list context messages")?;
        let mut messages = Vec::with_capacity(rows.len());
        let mut sent = HashMap::new();
        for row in rows {
            let files: Option<String> = row.try_get("sources_json")?;
            let message = decode_message(row)?;
            if let Some(files) = files {
                let files = serde_json::from_str(&files).context("decode the sources sent")?;
                sent.insert(message.message_id.clone(), files);
            }
            messages.push(message);
        }
        Ok((messages, sent))
    }
}

fn decode_compaction(row: SqliteRow) -> Result<Compaction> {
    Ok(Compaction {
        compaction_id: row.try_get("compaction_id")?,
        thread_id: row.try_get("thread_id")?,
        through_sequence: read_tokens(&row, "through_sequence")?,
        summary: row.try_get("summary")?,
        summary_tokens: read_tokens(&row, "summary_tokens")?,
    })
}

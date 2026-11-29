//! Taking a thread back to before one of the user's messages: that message and all
//! after it go, with the turns that answered them, the compactions that summed them up,
//! and the usage of the model calls that read them. The search index follows the
//! messages by a trigger.

use anyhow::{Context, Result, ensure};
use sqlx::Row;

use super::State;

pub use dusk_protocol::thread::UndoPoint;

impl State {
    /// The user's own messages, oldest first; messages from agents are not points.
    pub async fn undo_points(&self, thread_id: &str) -> Result<Vec<UndoPoint>> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            "SELECT sequence, content FROM messages
             WHERE thread_id = ? AND role = 'user' AND from_thread_id IS NULL ORDER BY sequence",
        )
        .bind(thread_id)
        .fetch_all(&self.pool)
        .await
        .context("list the undo points")?;
        rows.into_iter()
            .map(|(sequence, text)| {
                let sequence = sequence.try_into().context("negative message sequence")?;
                Ok(UndoPoint { sequence, text })
            })
            .collect()
    }

    /// Removes the user message at `sequence` and everything after it; returns its text.
    /// The thread must not be in a turn.
    pub async fn undo_from(&self, thread_id: &str, sequence: u64) -> Result<String> {
        let sequence = i64::try_from(sequence).context("sequence is too large")?;
        let mut transaction = self.pool.begin().await.context("begin undo")?;
        let row = sqlx::query(
            "SELECT content FROM messages WHERE thread_id = ? AND sequence = ?
                AND role = 'user' AND from_thread_id IS NULL",
        )
        .bind(thread_id)
        .bind(sequence)
        .fetch_optional(&mut *transaction)
        .await
        .context("read the undo point")?;
        let row = row.context("no message of yours at that point")?;
        let text: String = row.try_get("content")?;
        let running: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM turns WHERE thread_id = ? AND status = 'running')",
        )
        .bind(thread_id)
        .fetch_one(&mut *transaction)
        .await
        .context("look for a running turn")?;
        ensure!(!running, "the thread is in a turn; stop it first");
        // Later rows point at earlier ones, so they go first.
        let steps = [
            "DELETE FROM model_usage WHERE thread_id = ?1 AND (through_sequence >= ?2
                OR turn_id IN (SELECT turn_id FROM turns WHERE thread_id = ?1
                    AND (last_sequence >= ?2 OR response_message_id IN
                        (SELECT message_id FROM messages WHERE thread_id = ?1 AND sequence >= ?2)))
                OR compaction_id IN (SELECT compaction_id FROM compactions
                    WHERE thread_id = ?1 AND through_sequence >= ?2))",
            "DELETE FROM turns WHERE thread_id = ?1 AND (last_sequence >= ?2
                OR response_message_id IN
                    (SELECT message_id FROM messages WHERE thread_id = ?1 AND sequence >= ?2))",
            "DELETE FROM compactions WHERE thread_id = ?1 AND through_sequence >= ?2",
            // A source only the messages taken back sent goes with the next one again.
            "UPDATE sources SET delivered = 0 WHERE thread_id = ?1
                AND file IN (SELECT sent.value FROM messages, json_each(messages.sources_json) sent
                    WHERE thread_id = ?1 AND sequence >= ?2)
                AND file NOT IN (SELECT sent.value FROM messages,
                        json_each(messages.sources_json) sent
                    WHERE thread_id = ?1 AND sequence < ?2)",
            "DELETE FROM messages WHERE thread_id = ?1 AND sequence >= ?2",
            // The numbers of the messages gone are given again: their successors are
            // looked through for links to pull requests.
            "UPDATE threads SET pulls_scanned = MIN(pulls_scanned, MAX(?2 - 1, 0)) WHERE id = ?1",
        ];
        for step in steps {
            sqlx::query(step)
                .bind(thread_id)
                .bind(sequence)
                .execute(&mut *transaction)
                .await
                .context("undo")?;
        }
        // A question the undo took back no longer holds the goal.
        sqlx::query("UPDATE goals SET awaiting_user = 0 WHERE thread_id = ?")
            .bind(thread_id)
            .execute(&mut *transaction)
            .await?;
        transaction.commit().await.context("commit undo")?;
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        state::{State, TurnAnswer, TurnOutcome},
        testing::temp_state,
    };

    async fn exchange(state: &State, question: &str, answer: &str) {
        let pending = state.add_pending("thread", question).await.unwrap();
        state.admit_pending("thread", &pending).await.unwrap();
        let turn = state.start_turn("thread").await.unwrap().unwrap();
        let answer = TurnAnswer {
            content: answer.into(),
            reasoning: None,
        };
        let outcome = TurnOutcome::Completed(answer);
        state.finish_turn(&turn.turn_id, outcome).await.unwrap();
    }

    #[tokio::test]
    async fn a_search_within_chats_is_cut_before_the_limit() {
        use std::collections::HashSet;
        let state = temp_state("chat-search-within").await;
        let say = async |thread: &str, text: String| {
            let pending = state.add_pending(thread, &text).await.unwrap();
            state.admit_pending(thread, &pending).await.unwrap();
        };
        for thread in ["mine", "theirs"] {
            state.create_thread(thread, "test").await.unwrap();
        }
        // A long message ranks below short ones with the same word.
        say("mine", format!("zebra {}", "and other words ".repeat(200))).await;
        for _ in 0..12 {
            say("theirs", "zebra".to_owned()).await;
        }

        let chats = |found: Vec<dusk_protocol::thread::Found>| -> Vec<String> {
            found.into_iter().map(|found| found.thread_id).collect()
        };
        let all = chats(state.search_chats("zebra", 10, None).await.unwrap());
        assert_eq!(all.len(), 10);
        assert!(all.iter().all(|thread| thread == "theirs"));

        let only = |ids: &[&str]| {
            ids.iter()
                .map(|id| (*id).to_owned())
                .collect::<HashSet<_>>()
        };
        let mine = only(&["mine"]);
        let found = state.search_chats("zebra", 10, Some(&mine)).await.unwrap();
        assert_eq!(chats(found), ["mine"]);
        // An id is a value, whatever it spells.
        for ids in [only(&[]), only(&["nowhere", "x') OR 1=1 --", "\"]", "%"])] {
            let found = state.search_chats("zebra", 10, Some(&ids)).await.unwrap();
            assert!(found.is_empty());
        }
    }

    #[tokio::test]
    async fn chat_search_takes_any_text_as_words_never_as_a_query() {
        let state = temp_state("chat-search").await;
        state.create_thread("thread", "test").await.unwrap();
        exchange(
            &state,
            "why is the Cache \"cold\"?",
            "Because NEAR(it) starts empty",
        )
        .await;

        let found = state.search_chats("cache \"cold", 10, None).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].thread_id.as_str(), found[0].sequence),
            ("thread", 1)
        );
        assert!(found[0].snippet.contains("Cache \"cold\""));
        // Query syntax is text like any other, and matches nothing it does not spell.
        for text in ["NEAR(it)", "content : x", "a* OR b*", "\"\"\"", "-cold^2"] {
            let found = state.search_chats(text, 10, None).await.unwrap();
            assert_eq!(found.len(), usize::from(text == "NEAR(it)"), "{text}");
        }
        assert!(state.search_chats("ab", 10, None).await.is_err());
    }

    #[tokio::test]
    async fn undo_removes_the_message_and_all_after_it() {
        let state = temp_state("undo").await;
        state.create_thread("thread", "test").await.unwrap();
        exchange(&state, "first question", "first answer").await;
        exchange(&state, "second question", "second answer").await;
        state.add_compaction("thread", 4, "both").await.unwrap();
        let points = state.undo_points("thread").await.unwrap();
        assert_eq!(points.len(), 2);

        let text = state.undo_from("thread", points[1].sequence).await.unwrap();

        assert_eq!(text, "second question");
        let left: Vec<_> = state.list_messages("thread").await.unwrap();
        assert_eq!(left.len(), 2);
        let found = state.search_messages("thread", "second", 10).await.unwrap();
        assert!(found.is_empty(), "the index forgot them");
        sqlx::query("INSERT INTO messages_search (messages_search) VALUES ('integrity-check')")
            .execute(&state.pool)
            .await
            .expect("the index holds no deleted message");
        assert!(state.latest_compaction("thread").await.unwrap().is_none());
        // The thread goes on as before.
        exchange(&state, "third question", "third answer").await;
        assert_eq!(state.list_messages("thread").await.unwrap().len(), 4);
        assert!(
            state.undo_from("thread", 2).await.is_err(),
            "an answer is no point"
        );
    }
}

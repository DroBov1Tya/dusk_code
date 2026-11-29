//! Finished agents the user took off a chat's agent list. The list is the clients', but
//! what was put away is kept here so it stays away after a restart or a reload; work
//! brings an agent back, so one with a turn started since counts as back.

use anyhow::{Context, Result};

use super::{State, threads::below, timestamp_ms};

impl State {
    /// Puts away `agents`, threads below the chat `chat`; any other thread is left alone.
    pub async fn clear_agents(&self, chat: &str, agents: &[String]) -> Result<()> {
        let now = timestamp_ms()?;
        for agent in agents {
            sqlx::query(below!(
                "UPDATE threads SET cleared_at = ?2 WHERE id = ?3 AND id IN (SELECT id FROM below)"
            ))
            .bind(chat)
            .bind(now)
            .bind(agent)
            .execute(&self.pool)
            .await
            .context("put the agent away")?;
        }
        Ok(())
    }

    /// The agents below `chat` that are put away and have not started a turn since. One
    /// with a turn running, which may wait on the user's answer, is never among them.
    pub async fn cleared_agents(&self, chat: &str) -> Result<Vec<String>> {
        sqlx::query_scalar(below!(
            "SELECT threads.id FROM threads JOIN below ON threads.id = below.id
             WHERE threads.cleared_at IS NOT NULL AND NOT EXISTS (
                 SELECT 1 FROM turns WHERE turns.thread_id = threads.id
                   AND (turns.started_at > threads.cleared_at OR turns.status = 'running'))
             ORDER BY threads.id"
        ))
        .bind(chat)
        .fetch_all(&self.pool)
        .await
        .context("read the agents put away")
    }
}

#[cfg(test)]
mod tests {
    use crate::testing::temp_state;

    #[tokio::test]
    async fn a_cleared_agent_stays_away_until_it_works_again() {
        let state = temp_state("cleared_agents").await;
        for chat in ["chat", "other"] {
            state.create_thread(chat, "test").await.unwrap();
        }
        for (agent, chat) in [("a", "chat"), ("b", "chat"), ("x", "other")] {
            state
                .create_agent_thread(agent, chat, "general", agent)
                .await
                .unwrap();
        }
        let ids = |names: &[&str]| {
            names
                .iter()
                .map(|name| name.to_string())
                .collect::<Vec<_>>()
        };
        // Another chat's agent, or the chat itself, is not put away from here.
        state
            .clear_agents("chat", &ids(&["a", "b", "x", "chat"]))
            .await
            .unwrap();
        assert_eq!(state.cleared_agents("chat").await.unwrap(), ["a", "b"]);
        assert!(state.cleared_agents("other").await.unwrap().is_empty());

        // A turn started later brings it back.
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        state.add_user_message("b", "u1", "again").await.unwrap();
        state.start_turn("b").await.unwrap().unwrap();
        assert_eq!(state.cleared_agents("chat").await.unwrap(), ["a"]);
    }
}

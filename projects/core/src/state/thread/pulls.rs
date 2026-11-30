//! The pull requests of a chat: those a message of the user or the model, a tool result,
//! or a thread of one of its agents links, found by looking through each thread's new
//! messages once, and those whose head is the branch the chat or an agent of it works on.
//! Each is kept with the last state the forge told after it is merged or closed. The forge
//! reads live in `client::serve`.

use anyhow::{Context, Result};
use dusk_protocol::project::{PullState, PullStatus, ThreadPull, pull_numbers};
use sqlx::Row;

use super::{State, threads::chat_of, timestamp_ms};

/// The SQL of a JSON array of the pull requests of thread `$thread`, for `decode_list`.
/// One the forge said it has no such is left out until a read finds it.
macro_rules! pulls_json {
    ($thread:literal) => {
        concat!(
            "(SELECT json_group_array(json_array(repository, number, status, url))
              FROM (SELECT repository, number, status, url FROM thread_pulls
                    WHERE thread_pulls.thread_id = ",
            $thread,
            " AND (status IS NOT NULL OR misses = 0) ORDER BY added_at, rowid))"
        )
    };
}
pub(crate) use pulls_json;

/// The pull requests a chat keeps, at most: a message pasting a long list links no more.
pub const MAX_CHAT_PULLS: i64 = 50;

/// Reads in a row that find nothing before a pull request never found is read no more:
/// a mistyped number, or one of another repository's.
pub const MAX_MISSES: u32 = 5;

/// The pull requests one tool result may link and still count: a result that names more
/// is a listing (`gh pr list`, a changelog), not one the chat made or worked on.
pub const MAX_TOOL_LINKS: usize = 3;

/// One kept pull request of a chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptPull {
    pub thread_id: String,
    pub number: u64,
    pub pull: Option<PullStatus>,
    /// Reads in a row that found nothing.
    pub misses: u32,
}

impl KeptPull {
    /// Merged or closed, or never found: read no more unless the forge lists it again.
    pub fn settled(&self) -> bool {
        match &self.pull {
            Some(pull) => matches!(pull.state, PullState::Merged | PullState::Closed),
            None => self.misses >= MAX_MISSES,
        }
    }
}

/// A pull request as a chat keeps it: its checks counted, not listed, so the list of
/// chats stays small.
pub fn slim_pull(mut pull: PullStatus) -> PullStatus {
    pull.checks.list = Vec::new();
    pull
}

/// The pull requests a message of `role` links: pages that are `prefix` and a number, the
/// prefix being the project's own repository's, so a link to any other repository or
/// host counts for nothing. A tool result that links many is a listing and links none.
pub fn links(role: &str, text: &str, prefix: &str) -> Vec<u64> {
    let numbers = pull_numbers(text, prefix);
    if role == "tool" && numbers.len() > MAX_TOOL_LINKS {
        return Vec::new();
    }
    numbers
}

impl State {
    /// Looks through the messages of the chats started in `dir`, and of every agent thread
    /// under them, that were not looked through yet for links to `repository`'s pull
    /// requests, whose pages start with `prefix`, and keeps each new one for the chat.
    /// Answers with the chats that got one.
    pub async fn find_pull_links(
        &self,
        dir: &str,
        repository: &str,
        prefix: &str,
    ) -> Result<Vec<String>> {
        let mut transaction = self.pool.begin().await.context("begin the link search")?;
        // UNION: parent links that loop, which only a damaged database has, end the walk.
        let threads: Vec<(String, String, i64, i64)> = sqlx::query_as(
            "WITH RECURSIVE tree(id, chat) AS (
                SELECT threads.id, threads.id
                FROM threads JOIN thread_projects ON thread_projects.thread_id = threads.id
                WHERE thread_projects.dir = ? AND threads.parent_thread_id IS NULL
                UNION
                SELECT threads.id, tree.chat FROM threads JOIN tree
                    ON threads.parent_thread_id = tree.id)
             SELECT tree.id, tree.chat, threads.pulls_scanned,
                COALESCE((SELECT MAX(sequence) FROM messages
                          WHERE messages.thread_id = tree.id), 0)
             FROM tree JOIN threads ON threads.id = tree.id",
        )
        .bind(dir)
        .fetch_all(&mut *transaction)
        .await
        .context("find the folder's chats")?;
        let lower = prefix.to_ascii_lowercase();
        let now = timestamp_ms()?;
        let mut linked: Vec<String> = Vec::new();
        for (thread_id, chat, scanned, newest) in threads {
            if newest == scanned {
                continue;
            }
            // Fewer messages than were looked through: some were taken back, and the
            // numbers are given again. Looking through all again keeps nothing twice.
            let scanned = if newest < scanned { 0 } else { scanned };
            let mut kept: i64 =
                sqlx::query_scalar("SELECT count(*) FROM thread_pulls WHERE thread_id = ?")
                    .bind(&chat)
                    .fetch_one(&mut *transaction)
                    .await
                    .context("count the chat's pull requests")?;
            // SQLite's lower() lowers ASCII only, as `pull_numbers` compares.
            let texts: Vec<(String, String)> = sqlx::query_as(
                "SELECT role, content FROM messages
                 WHERE thread_id = ? AND sequence > ? AND sequence <= ?
                    AND role IN ('user', 'assistant', 'tool') AND instr(lower(content), ?) > 0
                 ORDER BY sequence",
            )
            .bind(&thread_id)
            .bind(scanned)
            .bind(newest)
            .bind(&lower)
            .fetch_all(&mut *transaction)
            .await
            .context("read the thread's new messages")?;
            let mut added = false;
            let numbers = texts
                .iter()
                .flat_map(|(role, text)| links(role, text, prefix));
            for number in numbers {
                if kept >= MAX_CHAT_PULLS {
                    break;
                }
                let url = format!("{prefix}{number}");
                let number = i64::try_from(number).context("pull request number is too large")?;
                let rows = sqlx::query(
                    "INSERT OR IGNORE INTO thread_pulls
                        (thread_id, repository, number, status, added_at, url)
                     VALUES (?, ?, ?, NULL, ?, ?)",
                )
                .bind(&chat)
                .bind(repository)
                .bind(number)
                .bind(now)
                .bind(url)
                .execute(&mut *transaction)
                .await
                .context("keep a chat's pull request")?
                .rows_affected();
                kept += i64::try_from(rows).context("too many rows")?;
                added |= rows == 1;
            }
            sqlx::query("UPDATE threads SET pulls_scanned = ? WHERE id = ?")
                .bind(newest)
                .bind(&thread_id)
                .execute(&mut *transaction)
                .await
                .context("mark the thread looked through")?;
            if added && !linked.contains(&chat) {
                linked.push(chat);
            }
        }
        transaction
            .commit()
            .await
            .context("commit the link search")?;
        Ok(linked)
    }

    /// Keeps each of `pulls` whose head is the branch a chat of `dir`, or an agent of it,
    /// works on in a worktree of its own, for that chat. A branch named as its own base
    /// is no work of the chat. Answers with the chats whose list changed.
    pub async fn link_branch_pulls(
        &self,
        dir: &str,
        repository: &str,
        pulls: &[PullStatus],
    ) -> Result<Vec<String>> {
        let mut linked: Vec<String> = Vec::new();
        if pulls.is_empty() {
            return Ok(linked);
        }
        let worktrees: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT thread_id, branch, base FROM thread_worktrees WHERE project = ?
             ORDER BY created_at, dir",
        )
        .bind(dir)
        .fetch_all(&self.pool)
        .await
        .context("read the folder's worktrees")?;
        for (thread_id, branch, base) in worktrees {
            let heads: Vec<&PullStatus> = pulls
                .iter()
                .filter(|pull| branch != base && pull.branch == branch)
                .collect();
            if heads.is_empty() {
                continue;
            }
            let Some(chat) = chat_of(&self.pool, &thread_id)
                .await
                .context("find the chat of a worktree")?
            else {
                continue;
            };
            let started: Option<String> =
                sqlx::query_scalar("SELECT dir FROM thread_projects WHERE thread_id = ?")
                    .bind(&chat)
                    .fetch_optional(&self.pool)
                    .await
                    .context("read the chat's folder")?;
            if started.as_deref() != Some(dir) {
                continue;
            }
            for pull in heads {
                if self.add_thread_pull(&chat, repository, pull).await? && !linked.contains(&chat) {
                    linked.push(chat.clone());
                }
            }
        }
        Ok(linked)
    }

    /// Keeps `pull` as a pull request of the chat, as when it was made from the chat.
    /// True when the chat's list changed.
    pub async fn add_thread_pull(
        &self,
        thread_id: &str,
        repository: &str,
        pull: &PullStatus,
    ) -> Result<bool> {
        let status =
            serde_json::to_string(&slim_pull(pull.clone())).context("write the pull request")?;
        let rows = sqlx::query(
            "INSERT INTO thread_pulls (thread_id, repository, number, status, added_at, url)
             VALUES (?, ?, ?, ?, ?, ?)
             ON CONFLICT (thread_id, repository, number) DO UPDATE
                SET status = excluded.status, misses = 0,
                    url = COALESCE(NULLIF(excluded.url, ''), thread_pulls.url)
             WHERE status IS NOT excluded.status",
        )
        .bind(thread_id)
        .bind(repository)
        .bind(i64::try_from(pull.number).context("pull request number is too large")?)
        .bind(status)
        .bind(timestamp_ms()?)
        .bind(&pull.url)
        .execute(&self.pool)
        .await
        .context("keep a chat's pull request")?
        .rows_affected();
        Ok(rows == 1)
    }

    /// The kept pull requests of `repository` in the chats started in `dir`: those never
    /// looked up first, then the least lately looked up, so each gets its turn to be read.
    pub async fn folder_pulls(&self, dir: &str, repository: &str) -> Result<Vec<KeptPull>> {
        let rows = sqlx::query(
            "SELECT thread_pulls.thread_id, number, status, misses
             FROM thread_pulls JOIN thread_projects
                ON thread_projects.thread_id = thread_pulls.thread_id
             WHERE thread_projects.dir = ? AND repository = ?
             ORDER BY tried_at IS NOT NULL, tried_at, added_at DESC",
        )
        .bind(dir)
        .bind(repository)
        .fetch_all(&self.pool)
        .await
        .context("read the folder's pull requests")?;
        rows.into_iter()
            .map(|row| {
                let number: i64 = row.try_get("number")?;
                let misses: i64 = row.try_get("misses")?;
                Ok(KeptPull {
                    misses: u32::try_from(misses).unwrap_or(u32::MAX),
                    thread_id: row.try_get("thread_id")?,
                    number: u64::try_from(number).context("negative pull request number")?,
                    pull: decode(row.try_get("status")?),
                })
            })
            .collect()
    }

    /// Stores what the forge now says of pull request `number` of the chat.
    pub async fn set_thread_pull(
        &self,
        thread_id: &str,
        repository: &str,
        pull: &PullStatus,
    ) -> Result<()> {
        let status =
            serde_json::to_string(&slim_pull(pull.clone())).context("write the pull request")?;
        sqlx::query(
            "UPDATE thread_pulls SET status = ?, misses = 0, url = COALESCE(NULLIF(?, ''), url)
             WHERE thread_id = ? AND repository = ? AND number = ?",
        )
        .bind(status)
        .bind(&pull.url)
        .bind(thread_id)
        .bind(repository)
        .bind(i64::try_from(pull.number).context("pull request number is too large")?)
        .execute(&self.pool)
        .await
        .context("store a chat's pull request")?;
        Ok(())
    }

    /// Pull request `number` of the chat was looked up now; `missed` when the forge was
    /// read and found nothing.
    pub async fn tried_thread_pull(
        &self,
        thread_id: &str,
        repository: &str,
        number: u64,
        missed: bool,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE thread_pulls SET tried_at = ?, misses = misses + ?
             WHERE thread_id = ? AND repository = ? AND number = ?",
        )
        .bind(timestamp_ms()?)
        .bind(i64::from(missed))
        .bind(thread_id)
        .bind(repository)
        .bind(i64::try_from(number).context("pull request number is too large")?)
        .execute(&self.pool)
        .await
        .context("note a look-up of a chat's pull request")?;
        Ok(())
    }

    /// The chat's pull requests, the first linked first.
    pub async fn thread_pulls(&self, thread_id: &str) -> Result<Vec<ThreadPull>> {
        let json: String = sqlx::query_scalar(concat!("SELECT ", pulls_json!("?"),))
            .bind(thread_id)
            .fetch_one(&self.pool)
            .await
            .context("read the chat's pull requests")?;
        Ok(decode_list(&json))
    }
}

/// A list `pulls_json` made. What the database holds is read leniently: a status of
/// another shape, as a newer build may write, counts as not read yet.
pub(crate) fn decode_list(json: &str) -> Vec<ThreadPull> {
    type Row = (String, u64, Option<String>, Option<String>);
    let Ok(rows) = serde_json::from_str::<Vec<Row>>(json) else {
        return Vec::new();
    };
    rows.into_iter()
        .map(|(repository, number, status, url)| {
            let pull = decode(status);
            let url = match &pull {
                Some(pull) => pull.url.clone(),
                None => url.unwrap_or_default(),
            };
            ThreadPull {
                repository,
                number,
                pull,
                url,
            }
        })
        .collect()
}

fn decode(status: Option<String>) -> Option<PullStatus> {
    serde_json::from_str(&status?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::thread::conversation::messages::{NewMessage, insert_message};
    use crate::testing::temp_dir;
    use dusk_protocol::project::Checks;

    const PREFIX: &str = "https://github.com/o/r/pull/";

    fn pull(number: u64, state: PullState) -> PullStatus {
        PullStatus {
            number,
            title: "Fix it".to_owned(),
            state,
            branch: "fix".to_owned(),
            author: String::new(),
            created: None,
            updated: None,
            added: 3,
            removed: 1,
            files: None,
            url: format!("{PREFIX}{number}"),
            checks_url: String::new(),
            checks: Checks::default(),
        }
    }

    #[tokio::test]
    async fn a_chat_keeps_the_pulls_it_linked_across_a_restart_and_a_delete() {
        let path = temp_dir("thread_pulls").join("state.db");
        let state = State::open(&path).await.unwrap();
        for (id, dir) in [("chat", "/p"), ("other", "/q")] {
            state.create_thread(id, "test").await.unwrap();
            state.set_thread_project(id, dir).await.unwrap();
        }
        state
            .create_agent_thread("agent", "chat", "general", "Aster-01")
            .await
            .unwrap();
        let say = async |thread: &str, message: NewMessage| {
            let mut transaction = state.pool.begin().await.unwrap();
            insert_message(&mut transaction, thread, &message, None, 1)
                .await
                .unwrap();
            transaction.commit().await.unwrap();
        };
        say("chat", NewMessage::user(&format!("look at {PREFIX}7"))).await;
        let said = format!("Opened {PREFIX}12 and {PREFIX}7; not https://github.com/x/r/pull/3");
        say("chat", NewMessage::assistant(said, None, Vec::new())).await;
        // A system prompt links nothing; an agent's thread links for its chat.
        say("chat", NewMessage::system(&format!("{PREFIX}30"))).await;
        say("agent", NewMessage::user(&format!("{PREFIX}40"))).await;
        say("other", NewMessage::user(&format!("{PREFIX}50"))).await;

        let linked = state.find_pull_links("/p", "o/r", PREFIX).await.unwrap();
        assert_eq!(linked, ["chat"]);
        assert!(
            state
                .find_pull_links("/p", "o/r", PREFIX)
                .await
                .unwrap()
                .is_empty()
        );
        let numbers = |pulls: Vec<ThreadPull>| pulls.iter().map(|p| p.number).collect::<Vec<_>>();
        assert_eq!(
            numbers(state.thread_pulls("chat").await.unwrap()),
            [7, 12, 40]
        );

        // Only the messages after the last search are read again.
        say(
            "chat",
            NewMessage::user(&format!("and {PREFIX}12, {PREFIX}9")),
        )
        .await;
        assert_eq!(
            state.find_pull_links("/p", "o/r", PREFIX).await.unwrap(),
            ["chat"]
        );
        assert_eq!(
            numbers(state.thread_pulls("chat").await.unwrap()),
            [7, 12, 40, 9]
        );

        let merged = pull(12, PullState::Merged);
        state.set_thread_pull("chat", "o/r", &merged).await.unwrap();
        // A row another build wrote in a shape this one does not read is not read yet.
        sqlx::query("UPDATE thread_pulls SET status = '{\"number\":\"x\"}' WHERE number = 9")
            .execute(&state.pool)
            .await
            .unwrap();
        state.close().await;

        let state = State::open(&path).await.unwrap();
        let kept = state.folder_pulls("/p", "o/r").await.unwrap();
        assert_eq!(kept.len(), 4);
        assert!(kept.iter().any(|k| k.number == 12 && k.settled()));
        assert!(kept.iter().any(|k| k.number == 9 && k.pull.is_none()));
        let listed = state.list_threads().await.unwrap();
        let chat = listed.iter().find(|thread| thread.id == "chat").unwrap();
        assert_eq!(numbers(chat.pulls.clone()), [7, 12, 40, 9]);
        assert_eq!(chat.pulls[1].pull.as_ref(), Some(&merged));
        assert_eq!(chat.pulls[1].repository, "o/r");
        assert!(
            listed
                .iter()
                .find(|t| t.id == "other")
                .unwrap()
                .pulls
                .is_empty()
        );

        // Made from the chat: kept at once, and told once.
        let made = pull(60, PullState::Open);
        assert!(state.add_thread_pull("other", "o/r", &made).await.unwrap());
        assert!(!state.add_thread_pull("other", "o/r", &made).await.unwrap());

        state.delete_thread("chat").await.unwrap();
        assert!(state.folder_pulls("/p", "o/r").await.unwrap().is_empty());
        state.close().await;
    }

    #[test]
    fn only_the_own_repositorys_pages_link_and_a_tool_listing_links_none() {
        // What `gh pr create` prints, and a forge tool's JSON.
        let made = "Creating pull request for fix into main\n\nhttps://github.com/o/r/pull/41\n";
        assert_eq!(links("tool", made, PREFIX), [41]);
        let json = r#"{"number":42,"html_url":"https://github.com/O/R/pull/42"}"#;
        assert_eq!(links("tool", json, PREFIX), [42]);
        // Another repository, another host, a look-alike, a new-pull page, an API address.
        for other in [
            "https://github.com/o/r2/pull/1",
            "https://github.com/x/r/pull/1",
            "https://github.com.evil.io/o/r/pull/1",
            "https://evil.io/https://github.com/o/r/pull/1x",
            "https://github.com/o/r/pull/new/fix",
            "https://api.github.com/repos/o/r/pulls/1",
            "https://github.com/o/r/pull/12abc",
        ] {
            assert!(links("tool", other, PREFIX).is_empty(), "{other}");
        }
        // A tool result naming more than a few is a listing; a message may name them.
        let listing: String = (1..=4).map(|n| format!("{PREFIX}{n}\n")).collect();
        assert!(links("tool", &listing, PREFIX).is_empty());
        assert_eq!(links("assistant", &listing, PREFIX), [1, 2, 3, 4]);
    }

    #[tokio::test]
    async fn an_agents_tool_results_link_pulls_for_its_chat() {
        let state = State::open(&temp_dir("thread_pulls_agents").join("state.db"))
            .await
            .unwrap();
        state.create_thread("chat", "test").await.unwrap();
        state.set_thread_project("chat", "/p").await.unwrap();
        state
            .create_agent_thread("agent", "chat", "general", "Aster-01")
            .await
            .unwrap();
        state
            .create_agent_thread("deeper", "agent", "general", "Aster-02")
            .await
            .unwrap();
        state
            .create_member_thread("member", "chat", "coder", "Coder-01")
            .await
            .unwrap();
        let say = async |thread: &str, message: NewMessage| {
            let mut transaction = state.pool.begin().await.unwrap();
            insert_message(&mut transaction, thread, &message, None, 1)
                .await
                .unwrap();
            transaction.commit().await.unwrap();
        };
        let made = |n: u64| NewMessage::tool(format!("call-{n}"), format!("{PREFIX}{n}\n"));
        say("chat", made(1)).await;
        say("deeper", made(2)).await;
        say("member", made(3)).await;
        let listing: String = (10..20).map(|n| format!("{PREFIX}{n} ")).collect();
        say("agent", NewMessage::tool("call-l".to_owned(), listing)).await;

        let linked = state.find_pull_links("/p", "o/r", PREFIX).await.unwrap();
        assert_eq!(linked, ["chat"]);
        let pulls = state.thread_pulls("chat").await.unwrap();
        let numbers: Vec<u64> = pulls.iter().map(|p| p.number).collect();
        assert_eq!(numbers.len(), 3);
        for n in [1, 2, 3] {
            assert!(numbers.contains(&n), "{n}");
        }
        // Not read yet: its state is unknown, its page known.
        assert!(pulls.iter().all(|p| p.pull.is_none()));
        assert_eq!(pulls[0].url, format!("{PREFIX}{}", pulls[0].number));
        for agent in ["agent", "deeper", "member"] {
            assert!(state.thread_pulls(agent).await.unwrap().is_empty());
        }
        // One the forge said it has no such is not listed until a read finds it.
        state
            .tried_thread_pull("chat", "o/r", 2, true)
            .await
            .unwrap();
        assert_eq!(state.thread_pulls("chat").await.unwrap().len(), 2);
        assert_eq!(state.folder_pulls("/p", "o/r").await.unwrap().len(), 3);

        // The branch an agent works on in a worktree: its pull request is the chat's.
        state
            .add_thread_worktree(&crate::state::ThreadWorktree {
                thread_id: "member".to_owned(),
                dir: "/p-wt".to_owned(),
                worktree_of: "/p".to_owned(),
                project: "/p".to_owned(),
                branch: "fix".to_owned(),
                base: "main".to_owned(),
                made_by: "chat".to_owned(),
            })
            .await
            .unwrap();
        let mut other = pull(7, PullState::Open);
        other.branch = "main".to_owned();
        let heads = [pull(5, PullState::Open), other];
        let linked = state.link_branch_pulls("/p", "o/r", &heads).await.unwrap();
        assert_eq!(linked, ["chat"]);
        let pulls = state.thread_pulls("chat").await.unwrap();
        let five = pulls.iter().find(|p| p.number == 5).unwrap();
        assert_eq!(five.pull.as_ref().map(|p| p.state), Some(PullState::Open));
        assert!(!pulls.iter().any(|p| p.number == 7));
        assert!(
            state
                .link_branch_pulls("/q", "o/r", &heads)
                .await
                .unwrap()
                .is_empty()
        );
        state.close().await;
    }

    #[tokio::test]
    async fn a_link_after_an_undo_is_kept_and_a_chat_keeps_a_bounded_list() {
        let state = State::open(&temp_dir("thread_pulls_undo").join("state.db"))
            .await
            .unwrap();
        state.create_thread("chat", "test").await.unwrap();
        state.set_thread_project("chat", "/p").await.unwrap();
        let say = async |text: String| {
            let mut transaction = state.pool.begin().await.unwrap();
            let message = NewMessage::user(&text);
            insert_message(&mut transaction, "chat", &message, None, 1)
                .await
                .unwrap();
            transaction.commit().await.unwrap();
        };
        let numbers = async || {
            let pulls = state.thread_pulls("chat").await.unwrap();
            pulls.iter().map(|p| p.number).collect::<Vec<_>>()
        };
        say("hello".to_owned()).await;
        say(format!("{PREFIX}1")).await;
        state.find_pull_links("/p", "o/r", PREFIX).await.unwrap();
        assert_eq!(numbers().await, [1]);

        // The message is taken back and another sent in its place, under its number.
        let points = state.undo_points("chat").await.unwrap();
        state.undo_from("chat", points[1].sequence).await.unwrap();
        say(format!("{PREFIX}2")).await;
        state.find_pull_links("/p", "o/r", PREFIX).await.unwrap();
        assert_eq!(numbers().await, [1, 2]);

        // A pasted list adds no more than the chat keeps.
        for chunk in 0..10 {
            let links: String = (0..10)
                .map(|n| format!("{PREFIX}{} ", 100 + chunk * 10 + n))
                .collect();
            say(links).await;
        }
        state.find_pull_links("/p", "o/r", PREFIX).await.unwrap();
        assert_eq!(numbers().await.len(), MAX_CHAT_PULLS as usize);

        // One never found is read no more after a few misses, and is not read first.
        for _ in 0..MAX_MISSES {
            let first = &state.folder_pulls("/p", "o/r").await.unwrap()[0];
            assert!(!first.settled());
            state
                .tried_thread_pull("chat", "o/r", 1, true)
                .await
                .unwrap();
        }
        let kept = state.folder_pulls("/p", "o/r").await.unwrap();
        let one = kept.iter().find(|k| k.number == 1).unwrap();
        assert!(one.settled());
        assert_eq!(kept.last().unwrap().number, 1);
        // Found after all: it is read again until merged.
        state
            .set_thread_pull("chat", "o/r", &pull(1, PullState::Open))
            .await
            .unwrap();
        let kept = state.folder_pulls("/p", "o/r").await.unwrap();
        let one = kept.iter().find(|k| k.number == 1).unwrap();
        assert!(!one.settled() && one.misses == 0);
        state.close().await;
    }
}

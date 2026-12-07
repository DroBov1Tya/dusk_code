use crate::state::State;
use crate::testing::{temp_dir, temp_state};

async fn listed(state: &State) -> Vec<String> {
    let threads = state.list_threads().await.unwrap();
    threads.into_iter().map(|thread| thread.id).collect()
}

async fn found(state: &State, text: &str) -> Vec<String> {
    let found = state.search_chats(text, 10, None).await.unwrap();
    found.into_iter().map(|found| found.thread_id).collect()
}

async fn say(state: &State, thread: &str, text: &str) {
    let pending = state.add_pending(thread, text).await.unwrap();
    state.admit_pending(thread, &pending).await.unwrap();
}

#[tokio::test]
async fn an_archived_chat_leaves_the_lists_and_the_search_until_restored() {
    let state = temp_state("archive-chat").await;
    for id in ["a", "b"] {
        state.create_thread(id, "test").await.unwrap();
        state.set_thread_project(id, "/p").await.unwrap();
        say(&state, id, "zebra crossing").await;
    }
    state
        .create_agent_thread("agent", "a", "general", "agent")
        .await
        .unwrap();
    assert!(state.archive_thread("agent").await.is_err());

    assert!(state.archive_thread("a").await.unwrap());
    assert!(!state.archive_thread("a").await.unwrap());
    assert_eq!(listed(&state).await, ["b"]);
    assert_eq!(state.project_threads("/p").await.unwrap().len(), 1);
    assert_eq!(found(&state, "zebra").await, ["b"]);
    assert!(state.thread_archived("a").await.unwrap());
    assert!(state.thread_archived("agent").await.unwrap());
    let archive = state.archive().await.unwrap();
    assert_eq!(archive.chats.len(), 1);
    assert_eq!(archive.chats[0].id, "a");
    assert_eq!(archive.chats[0].messages, 1);
    assert!(archive.hides("a") && !archive.hides("b"));
    // Its messages stay.
    assert_eq!(state.list_messages("a").await.unwrap().len(), 1);

    assert!(state.unarchive_thread("a").await.unwrap());
    let mut back = listed(&state).await;
    back.sort();
    assert_eq!(back, ["a", "b"]);
    assert_eq!(found(&state, "zebra").await.len(), 2);
    assert!(state.archive().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_project_comes_back_with_exactly_the_chats_it_hid() {
    let state = temp_state("archive-project").await;
    state.create_project("p", "P", "", "/p").await.unwrap();
    for id in ["kept", "alone", "elsewhere"] {
        state.create_thread(id, "test").await.unwrap();
    }
    state.set_thread_project("kept", "/p").await.unwrap();
    state.set_thread_project("alone", "/p").await.unwrap();
    state.set_thread_project("elsewhere", "/q").await.unwrap();
    // Archived on its own before its project was.
    state.archive_thread("alone").await.unwrap();

    assert!(state.archive_project("p").await.unwrap());
    assert!(state.project_archived("p").await.unwrap());
    assert_eq!(listed(&state).await, ["elsewhere"]);
    assert!(state.shown_projects().await.unwrap().is_empty());
    assert_eq!(state.list_projects().await.unwrap().len(), 1);
    assert!(state.thread_archived("kept").await.unwrap());
    let archive = state.archive().await.unwrap();
    assert_eq!(archive.projects.len(), 1);
    assert_eq!(archive.projects[0].chats, ["kept"]);
    // The chat archived on its own waits under its project.
    assert!(archive.chats.is_empty());

    assert!(state.unarchive_project("p").await.unwrap());
    assert!(!state.unarchive_project("p").await.unwrap());
    let mut back = listed(&state).await;
    back.sort();
    assert_eq!(back, ["elsewhere", "kept"]);
    let archive = state.archive().await.unwrap();
    assert_eq!(archive.chats.len(), 1);
    assert_eq!(archive.chats[0].id, "alone");
    assert_eq!(archive.chats[0].project_name.as_deref(), Some("P"));
    assert!(state.archive_project("ghost").await.is_err());
}

#[tokio::test]
async fn a_database_from_before_the_archive_gets_its_columns() {
    let path = temp_dir("archive_migration").join("state.db");
    let older: Vec<_> = sqlx::migrate!("src/state/db/migrations")
        .iter()
        .filter(|migration| migration.version < 68)
        .cloned()
        .collect();
    let migrator = sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(older),
        ..sqlx::migrate::Migrator::DEFAULT
    };
    tokio::fs::create_dir_all(path.parent().unwrap())
        .await
        .unwrap();
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true)
        .foreign_keys(true);
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await
        .unwrap();
    migrator.run(&pool).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO threads (id, source, created_at) VALUES ('old', 'test', 1);
         INSERT INTO projects (id, name, description, dir, created_at)
            VALUES ('p', 'P', '', '/p', 1);",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;

    let state = State::open(&path).await.unwrap();
    assert_eq!(listed(&state).await, ["old"]);
    assert_eq!(state.shown_projects().await.unwrap().len(), 1);
    assert!(state.archive_thread("old").await.unwrap());
    assert!(listed(&state).await.is_empty());
    state.close().await;
}

#[tokio::test]
async fn the_schedules_of_an_archived_project_wait() {
    use dusk_protocol::project::{Repeat, Schedule};
    let state = temp_state("archive-schedules").await;
    state.create_project("p", "P", "", "/p").await.unwrap();
    let schedule = Schedule {
        id: "s".into(),
        project_id: Some("p".into()),
        prompt: "go".into(),
        repeat: Repeat::Interval { minutes: 60 },
        enabled: true,
        model: None,
        next_run_at: Some(10),
        last_run_at: None,
        last_thread_id: None,
    };
    state.save_schedule(&schedule).await.unwrap();
    assert_eq!(state.due_schedules(20).await.unwrap().len(), 1);
    state.archive_project("p").await.unwrap();
    assert!(state.due_schedules(20).await.unwrap().is_empty());
    assert_eq!(state.archive().await.unwrap().projects[0].schedules, 1);
    state.unarchive_project("p").await.unwrap();
    assert_eq!(state.due_schedules(20).await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_schedule_without_a_project_is_kept_and_comes_due() {
    use dusk_protocol::project::{Repeat, Schedule};
    let state = temp_state("schedule-no-project").await;
    let schedule = Schedule {
        id: "s".into(),
        project_id: None,
        prompt: "go".into(),
        repeat: Repeat::Interval { minutes: 60 },
        enabled: true,
        model: Some("p/m".into()),
        next_run_at: Some(10),
        last_run_at: None,
        last_thread_id: None,
    };
    state.save_schedule(&schedule).await.unwrap();
    assert_eq!(
        state.list_schedules().await.unwrap(),
        vec![schedule.clone()]
    );
    assert_eq!(state.due_schedules(20).await.unwrap(), vec![schedule]);
    state.close().await;
}

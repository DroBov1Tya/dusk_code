-- A scheduled task may have no project: it then runs where chats without one work. SQLite
-- cannot drop a NOT NULL, so `schedules` is made again and its rows copied; its models'
-- table too, since dropping `schedules` would take their rows by the cascade.
CREATE TABLE schedules_new (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    prompt TEXT NOT NULL,
    repeat TEXT NOT NULL,
    enabled INTEGER NOT NULL,
    next_run_at INTEGER,
    last_run_at INTEGER,
    last_thread_id TEXT,
    created_at INTEGER NOT NULL
);

CREATE TABLE schedule_models_new (
    schedule_id TEXT PRIMARY KEY REFERENCES schedules_new(id) ON DELETE CASCADE,
    model TEXT NOT NULL CHECK (length(trim(model)) > 0)
);

INSERT INTO schedules_new (id, project_id, prompt, repeat, enabled, next_run_at,
                           last_run_at, last_thread_id, created_at)
SELECT id, project_id, prompt, repeat, enabled, next_run_at, last_run_at, last_thread_id,
       created_at
FROM schedules;
INSERT INTO schedule_models_new (schedule_id, model)
SELECT schedule_id, model FROM schedule_models;

-- The child first, so dropping the parent cascades into nothing.
DROP TABLE schedule_models;
DROP TABLE schedules;
ALTER TABLE schedules_new RENAME TO schedules;
ALTER TABLE schedule_models_new RENAME TO schedule_models;

CREATE INDEX schedules_next_run ON schedules(next_run_at);

-- The project graph of a branch. A thread in a worktree of its own reads and writes a
-- copy of its project's graph, measured against the files as they are in the worktree,
-- so a file changed on the branch is stale there and nowhere else. The copy is folded
-- into the graph the branch merges into and goes with the worktree's record.
--
-- `graph_files.project` becomes the graph's key: a saved project's folder, or
-- 'worktree:' and the worktree's folder for a branch, which is no project, so the
-- foreign key to `projects` goes. SQLite cannot drop one, so the three tables are made
-- again, rows and ids kept, and a trigger drops a removed project's graph instead.
CREATE TABLE graph_files_new (
    id INTEGER PRIMARY KEY,
    project TEXT NOT NULL CHECK (length(project) > 0),
    path TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 1024),
    lines INTEGER NOT NULL CHECK (lines >= 0),
    bytes INTEGER NOT NULL CHECK (bytes >= 0),
    hash TEXT NOT NULL CHECK (length(hash) IN (0, 64)),
    modified_ms INTEGER NOT NULL,
    summary TEXT NOT NULL DEFAULT '' CHECK (length(summary) <= 400),
    summary_hash TEXT CHECK (summary_hash IS NULL OR length(summary_hash) = 64),
    written_by TEXT CHECK (written_by IS NULL OR length(written_by) <= 64),
    by_user INTEGER NOT NULL DEFAULT 0 CHECK (by_user IN (0, 1)),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0),
    UNIQUE (project, path)
);

CREATE TABLE graph_nodes_new (
    id INTEGER PRIMARY KEY,
    file_id INTEGER NOT NULL REFERENCES graph_files_new(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 128),
    kind TEXT NOT NULL CHECK (kind IN
        ('module', 'type', 'function', 'service', 'test', 'config', 'doc', 'other')),
    line INTEGER CHECK (line IS NULL OR line > 0),
    end_line INTEGER CHECK (end_line IS NULL OR (line IS NOT NULL AND end_line >= line)),
    summary TEXT NOT NULL DEFAULT '' CHECK (length(summary) <= 200),
    source_hash TEXT NOT NULL CHECK (length(source_hash) = 64),
    written_by TEXT CHECK (written_by IS NULL OR length(written_by) <= 64),
    by_user INTEGER NOT NULL DEFAULT 0 CHECK (by_user IN (0, 1)),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0),
    UNIQUE (file_id, name, kind)
);

CREATE TABLE graph_edges_new (
    id INTEGER PRIMARY KEY,
    from_file INTEGER NOT NULL REFERENCES graph_files_new(id) ON DELETE CASCADE,
    from_node INTEGER NOT NULL DEFAULT 0,
    to_name TEXT NOT NULL CHECK (length(to_name) BETWEEN 1 AND 256),
    kind TEXT NOT NULL CHECK (kind IN
        ('uses', 'imports', 'calls', 'covers', 'configures', 'implements')),
    source_hash TEXT NOT NULL CHECK (length(source_hash) = 64),
    written_by TEXT CHECK (written_by IS NULL OR length(written_by) <= 64),
    by_user INTEGER NOT NULL DEFAULT 0 CHECK (by_user IN (0, 1)),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0),
    UNIQUE (from_file, from_node, to_name, kind)
);

INSERT INTO graph_files_new SELECT id, project, path, lines, bytes, hash, modified_ms,
    summary, summary_hash, written_by, by_user, updated_at FROM graph_files;
INSERT INTO graph_nodes_new SELECT id, file_id, name, kind, line, end_line, summary,
    source_hash, written_by, by_user, updated_at FROM graph_nodes;
INSERT INTO graph_edges_new SELECT id, from_file, from_node, to_name, kind, source_hash,
    written_by, by_user, updated_at FROM graph_edges;

-- Children first, so dropping a parent cascades into nothing.
DROP TABLE graph_edges;
DROP TABLE graph_nodes;
DROP TABLE graph_files;
ALTER TABLE graph_files_new RENAME TO graph_files;
ALTER TABLE graph_nodes_new RENAME TO graph_nodes;
ALTER TABLE graph_edges_new RENAME TO graph_edges;

CREATE INDEX graph_nodes_name ON graph_nodes(name);
CREATE INDEX graph_edges_to ON graph_edges(to_name);

CREATE TRIGGER graph_node_edges_delete AFTER DELETE ON graph_nodes BEGIN
    DELETE FROM graph_edges WHERE from_node = old.id;
END;

-- What the foreign key did: a removed project takes its graph along. A moved one has
-- its graph forgotten by the core first (`update_project`).
CREATE TRIGGER graph_project_delete AFTER DELETE ON projects BEGIN
    DELETE FROM graph_files WHERE project = old.dir;
END;

-- A branch's graph, made the first time a thread in the worktree asks for it.
CREATE TABLE graph_branches (
    -- The worktree's folder; its graph's rows are keyed 'worktree:' || worktree. Gone
    -- with the worktree's record: merged (folded first), abandoned or forgotten.
    worktree TEXT PRIMARY KEY NOT NULL
        REFERENCES thread_worktrees(dir) ON DELETE CASCADE,
    project TEXT NOT NULL REFERENCES projects(dir) ON DELETE CASCADE ON UPDATE CASCADE,
    created_at INTEGER NOT NULL CHECK (created_at >= 0)
);

-- The files whose facts a thread wrote or fixed on the branch: these are folded.
CREATE TABLE graph_branch_touched (
    worktree TEXT NOT NULL REFERENCES graph_branches(worktree) ON DELETE CASCADE,
    path TEXT NOT NULL CHECK (length(path) BETWEEN 1 AND 1024),
    PRIMARY KEY (worktree, path)
);

CREATE TRIGGER graph_branch_delete AFTER DELETE ON graph_branches BEGIN
    DELETE FROM graph_files WHERE project = 'worktree:' || old.worktree;
END;

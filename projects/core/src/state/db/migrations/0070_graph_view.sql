-- The project graph, shown. A record now says which commit it was written against, a
-- node may carry tags (roles such as entry or serialize, a closed set the core checks)
-- and has more kinds to choose from, an edge has more kinds, and an edge the user
-- removed is kept as removed, so an agent's later record does not bring it back while
-- the file is unchanged.
ALTER TABLE graph_files ADD COLUMN commit_sha TEXT
    CHECK (commit_sha IS NULL OR length(commit_sha) BETWEEN 7 AND 64);
-- When that commit was made, Unix milliseconds.
ALTER TABLE graph_files ADD COLUMN commit_ms INTEGER;
-- The file had uncommitted changes when the record was written.
ALTER TABLE graph_files ADD COLUMN commit_dirty INTEGER NOT NULL DEFAULT 0
    CHECK (commit_dirty IN (0, 1));
-- When an agent last recorded the file; `updated_at` moves on other writes too.
ALTER TABLE graph_files ADD COLUMN recorded_at INTEGER;

-- SQLite cannot widen a CHECK, so the two tables are made again, rows and ids kept.
CREATE TABLE graph_nodes_new (
    id INTEGER PRIMARY KEY,
    file_id INTEGER NOT NULL REFERENCES graph_files(id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 128),
    kind TEXT NOT NULL CHECK (kind IN
        ('function', 'method', 'type', 'trait', 'impl', 'enum', 'constant', 'module', 'test',
         'service', 'config', 'doc', 'other')),
    line INTEGER CHECK (line IS NULL OR line > 0),
    end_line INTEGER CHECK (end_line IS NULL OR (line IS NOT NULL AND end_line >= line)),
    summary TEXT NOT NULL DEFAULT '' CHECK (length(summary) <= 200),
    -- Tags from the core's closed set, `,` between them, sorted; '' for none.
    tags TEXT NOT NULL DEFAULT '' CHECK (length(tags) <= 128),
    source_hash TEXT NOT NULL CHECK (length(source_hash) = 64),
    written_by TEXT CHECK (written_by IS NULL OR length(written_by) <= 64),
    by_user INTEGER NOT NULL DEFAULT 0 CHECK (by_user IN (0, 1)),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0),
    UNIQUE (file_id, name, kind)
);

CREATE TABLE graph_edges_new (
    id INTEGER PRIMARY KEY,
    from_file INTEGER NOT NULL REFERENCES graph_files(id) ON DELETE CASCADE,
    from_node INTEGER NOT NULL DEFAULT 0,
    to_name TEXT NOT NULL CHECK (length(to_name) BETWEEN 1 AND 256),
    kind TEXT NOT NULL CHECK (kind IN
        ('calls', 'implements', 'extends', 'uses', 'reads', 'writes', 'imports', 'covers',
         'configures')),
    -- The user said there is no such edge: kept so a record does not write it again.
    removed INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
    source_hash TEXT NOT NULL CHECK (length(source_hash) = 64),
    written_by TEXT CHECK (written_by IS NULL OR length(written_by) <= 64),
    by_user INTEGER NOT NULL DEFAULT 0 CHECK (by_user IN (0, 1)),
    updated_at INTEGER NOT NULL CHECK (updated_at >= 0),
    UNIQUE (from_file, from_node, to_name, kind)
);

INSERT INTO graph_nodes_new SELECT id, file_id, name, kind, line, end_line, summary, '',
    source_hash, written_by, by_user, updated_at FROM graph_nodes;
INSERT INTO graph_edges_new SELECT id, from_file, from_node, to_name, kind, 0, source_hash,
    written_by, by_user, updated_at FROM graph_edges;

DROP TABLE graph_edges;
DROP TABLE graph_nodes;
ALTER TABLE graph_nodes_new RENAME TO graph_nodes;
ALTER TABLE graph_edges_new RENAME TO graph_edges;

CREATE INDEX graph_nodes_name ON graph_nodes(name);
CREATE INDEX graph_edges_to ON graph_edges(to_name);

CREATE TRIGGER graph_node_edges_delete AFTER DELETE ON graph_nodes BEGIN
    DELETE FROM graph_edges WHERE from_node = old.id;
END;

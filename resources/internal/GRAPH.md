Describe this project into the project graph with the `project_graph` tool. Nothing parses the code: the graph holds what you record, and it is what you and other agents read later to find a function's callers before changing it.

Scope: {scope}

1. Call `project_graph` with action `status` to see how much is described and which files are left. Describe only files it lists. Skip generated, vendored, lock, binary and data files, and name what you skipped in your report.
2. Go in an order that keeps edges resolvable: first the files that depend on little (types, constants, helpers), then the files that use them, entry points last.
3. For each file: read it, then `record` it in one call:
   - `summary`: what the file is for, in one or two sentences;
   - `nodes`: each function, method, type, trait, impl, enum and constant that matters, with `name`, `kind`, `line`, a one-line `summary` of what it does (required for every node: a record with a node that has none is refused), and `tags` where one fits (entry, serialize, deserialize, io, network, storage, ui, test, config);
   - `edges`: what each node calls, implements, extends, uses, reads, writes or imports, with `from` (a node of this file), `to` (a node of this file by name, or `path#name` in another file) and `kind`.
4. Work in batches: read several files in one step, then send their `record` calls together in the next.
5. Change no file. Record only what you read; never guess a node or an edge.
6. Nobody reads along and nobody answers: this runs in the background, outside any chat. Ask nothing and wait for nothing; go on until the scope is done. Then report in two lines: how many files of how many are described now, and what you skipped.

// Translate FreeHand's workbench data into typed Dusk requests. The connected core
// validates the client's scope, project roots, repository actions and settings.
(() => {
  const status = () => window.dusk.status() || {};
  const request = async (wire) => {
    const result = await window.dusk.request(wire);
    if (result?.Error) throw new Error(result.Error);
    return result;
  };
  const project = (operation) => request({ Project: operation });
  const settings = (operation) => request({ Settings: operation });
  const command = async (operation) => (await request({ Command: operation })).Answer;
  const catalog = (operation) => request({ Catalog: operation });
  const unsupported = (action) => { throw new Error(`The connected Dusk core does not provide ${action} here.`); };
  const join = (dir, path) => path === "." || !path ? dir : dir.replace(/\/$/, "") + "/" + path;
  const base = (path) => path.split("/").pop();
  const absolute = (path) => path.startsWith("/") || /^[a-z]:[\\/]/i.test(path);
  const same = (a, b) => a && b && a.replaceAll("\\", "/").replace(/\/$/, "") === b.replaceAll("\\", "/").replace(/\/$/, "");
  async function place(params) {
    let dir = params.folder || params.cwd;
    if (params.session) {
      const { Threads } = await request({ Thread: "List" });
      const thread = Threads.find((thread) => thread.id === params.session);
      if (!thread) throw new Error("This conversation is no longer available.");
      dir = thread.branch?.dir || thread.project || status().workspace_dir;
    }
    if (!dir) throw new Error("Choose a project first.");
    return dir;
  }
  async function saved(params) {
    const [dir, { Projects }] = await Promise.all([place(params), project("List")]);
    const found = Projects.find((p) => same(p.dir, dir));
    if (!found) throw new Error("Open this working folder as a saved Dusk project to browse its files and repository.");
    return found;
  }
  async function filename(sid, path) {
    return absolute(path) ? path : join(await place({ session: sid }), path);
  }
  const image = (path) => /\.(png|jpe?g|gif|webp)$/i.test(path);
  async function fileURL(sid, path) {
    path = await filename(sid, path);
    if (image(path)) return "/api/output?path=" + encodeURIComponent(path);
    if (/\.pdf$/i.test(path)) return "/api/document?path=" + encodeURIComponent(path);
    const { File } = await project({ ReadFile: { path } });
    const url = URL.createObjectURL(new Blob([File.text], { type: "text/plain;charset=utf-8" }));
    setTimeout(() => URL.revokeObjectURL(url), 60000);
    return url;
  }
  function delimited(text, delimiter) {
    const rows = [];
    let row = [], cell = "", quoted = false, cut = false;
    const addCell = () => {
      if (row.length < 100) row.push(cell); else cut = true;
      cell = "";
    };
    const addRow = () => { addCell(); rows.push(row); row = []; };
    text = text.replace(/^\uFEFF/, "");
    for (let i = 0; i < text.length; i++) {
      const ch = text[i];
      if (quoted) {
        if (ch === '"') {
          if (text[i + 1] === '"') { cell += '"'; i++; } else quoted = false;
        } else cell += ch;
      } else if (ch === '"' && !cell.length) quoted = true;
      else if (ch === delimiter) addCell();
      else if (ch === "\r" || ch === "\n") {
        if (ch === "\r" && text[i + 1] === "\n") i++;
        addRow();
        if (rows.length === 1000) { cut ||= i + 1 < text.length; break; }
      } else cell += ch;
    }
    if (quoted) throw new Error("An opening quotation mark in the table has no closing quotation mark.");
    if (rows.length < 1000 && (row.length || cell || (text && !/[\r\n]$/.test(text)))) addRow();
    return { rows, cut };
  }
  async function files(params) {
    if (params.root === "session") unsupported("a listing of private conversation data");
    const [dir, { Projects }] = await Promise.all([place(params), project("List")]);
    const matched = Projects.find((p) => same(p.dir, dir));
    let rel = params.path || "";
    const root = dir.replaceAll("\\", "/").replace(/\/$/, "");
    rel = rel.replaceAll("\\", "/");
    if (rel === "." || same(dir, rel)) rel = "";
    else if (rel.startsWith(root + "/")) rel = rel.slice(root.length + 1);
    if (absolute(rel) || rel.split("/").includes("..")) throw new Error("Choose a directory inside this project.");
    if (!matched) {
      // The core lists loose workspace outputs separately from a saved project's tree.
      // The listing includes files and their enclosing folders, but omits empty folders.
      const workspace = (status().workspace_dir || "").replaceAll("\\", "/").replace(/\/$/, "");
      if (!workspace || (root !== workspace && !root.startsWith(workspace + "/")))
        throw new Error("Open this working folder as a saved project to browse it.");
      const folder = join(root, rel).replace(/\/$/, ""), entries = new Map();
      const { Outputs } = await project("Outputs");
      for (const output of Outputs) {
        const path = output.path.replaceAll("\\", "/");
        if (!path.startsWith(folder + "/")) continue;
        const [name, ...rest] = path.slice(folder.length + 1).split("/");
        if (!entries.has(name)) entries.set(name, { name, path: join(folder, name), directory: rest.length > 0,
          bytes: rest.length ? undefined : output.bytes, modified: output.modified });
      }
      return { root: dir, folder: folder || "/", items: [...entries.values()] };
    }
    const { Files } = await project({ Files: { id: matched.id, path: rel } });
    return { root: dir, folder: join(dir, rel), items: Files.map((f) => ({
      name: base(f.path), path: join(dir, f.path), directory: f.is_dir,
    })) };
  }
  const patchFor = (f) => [`diff --git a/${f.path} b/${f.path}`, `--- a/${f.path}`, `+++ b/${f.path}`,
    ...f.hunks.flatMap((h) => [h.header, ...h.lines.map((line) =>
      ({ Context: " ", Added: "+", Removed: "-" }[line.kind] + line.text))])].join("\n");
  async function changed(sid, params) {
    const { FileChanges } = await request({ Work: { FileChanges: { thread_id: sid } } });
    const { Messages } = await request({ Thread: { Messages: { thread_id: sid } } });
    const last = Messages.filter((m) => m.role === "User" && !m.from_thread_id && !m.from_job_id).at(-1);
    const selected = FileChanges.filter((c) => params.commit ? c.turn_id === params.commit
      : !last || c.at >= last.created_at).reverse();
    const byPath = new Map();
    const patches = [];
    for (const change of selected) {
      const file = byPath.get(change.path) || { path: change.path, added: 0, deleted: 0, binary: false };
      file.status = { Created: "A", Modified: "M", Deleted: "D" }[change.kind];
      if (change.diff) {
        const lines = change.diff.split("\n");
        file.added += lines.filter((s) => s.startsWith("+") && !s.startsWith("+++")).length;
        file.deleted += lines.filter((s) => s.startsWith("-") && !s.startsWith("---")).length;
        patches.push(change.diff.startsWith("diff --git") ? change.diff
          : `diff --git a/${change.path} b/${change.path}\n${change.diff}`);
      }
      byPath.set(change.path, file);
    }
    return { files: [...byPath.values()], patch: patches.join("\n"), label: last?.content?.slice(0, 200) || "",
      cut: selected.some((c) => c.diff_cut), can_revert: false };
  }
  async function git(params, summary) {
    const { id, dir } = await saved(params);
    const { Git } = await project({ Git: { id } });
    const files = Git.changes.map((change) => {
      const c = { Added: "A", Modified: "M", Deleted: "D", Renamed: "R", Untracked: "?", Conflicted: "U" }[change.kind];
      return { path: change.path, index: change.staged || c === "?" ? c : " ", worktree: change.staged ? " " : c };
    });
    const [ahead, behind] = Git.ahead_behind || [0, 0];
    const repo = !!(Git.branch || Git.worktrees.length || Git.web || Git.branches.length);
    const history = repo ? (await project({ GitHistory: { id } })).GitHistory
      : { commits: [], stashes: [], remotes: [], upstream: null, checkout_root: false };
    const pr = summary && params.pr !== "0" && repo
      ? (await project("PullSummaries")).PullSummaries.find((p) => p.project_id === id)?.pulls.find((p) => p.branch === Git.branch && p.state === "Open") : null;
    return { repo, branch: Git.branch, branches: Git.branches, root: dir, files, changes: files.length,
      changed: files.map((f) => f.path), remotes: history.remotes,
      remote: history.upstream?.split("/")[0] || (history.remotes.includes("origin") ? "origin" : ""),
      ahead, behind, upstream: history.upstream || "", commits: history.commits, stashes: history.stashes,
      checkoutRoot: history.checkout_root, pr, worktrees: Git.worktrees.map((w) => ({
        worktree: w.path, branch: w.branch })), quick: files.length ? { action: "commit", label: "Commit" }
        : pr ? { action: "view-pr", label: "View PR" } : ahead ? { action: "push", label: "Push" }
        : behind ? { action: "pull", label: "Pull" } : {} };
  }
  async function mutateGit(p) {
    const { id } = await saved(p);
    const change = async (operation) => (await project({ Repository: { id, request: operation } })).GitDone;
    const { action, paths, branch, message } = p;
    let result;
    switch (action) {
      case "switch": await project({ SwitchBranch: { id, branch } }); break;
      case "branch": result = await change({ CreateBranch: { name: branch, base: null, switch: true } }); break;
      case "branch-delete": case "stash": case "stash-pop": case "remote-add": case "remote-remove": {
        if (!p.confirm) throw new Error("Confirm this Git operation.");
        const operation = { "branch-delete": { DeleteMergedBranch: { branch } }, stash: "Stash", "stash-pop": "PopStash",
          "remote-add": { AddRemote: { name: p.name, url: p.url } }, "remote-remove": { RemoveRemote: { name: p.name } } };
        result = await change(operation[action]); break;
      }
      case "stage": result = await change({ Stage: { paths } }); break;
      case "unstage": result = await change({ Unstage: { paths } }); break;
      case "discard":
        if (!p.confirm) throw new Error("Confirm discarding the selected files.");
        for (const path of paths) result = await change({ Discard: { path } });
        break;
      case "commit": result = await change({ Commit: { message } }); break;
      case "commit-all": case "commit-push": case "create-pr":
        if (action !== "commit-all" && !p.confirm) throw new Error("Confirm publishing this branch.");
        if (action !== "create-pr" || message) {
          if (!message?.trim()) throw new Error("Enter a commit message.");
          await change("StageAll");
          result = await change({ Commit: { message } });
        }
        if (action !== "commit-all") result = await change("Push");
        if (action === "create-pr") {
          const { Git } = await project({ Git: { id } });
          const { PullStatus } = await project({ CreatePull: { id, title: message || Git.branch,
            body: "", base: null, thread_id: p.session || null } });
          return { created: true, url: PullStatus.url };
        }
        break;
      case "merge": result = await change({ Merge: { branch } }); break;
      case "worktree-add": {
        result = await change({ AddWorktree: { branch, base: null } });
        const { Git } = await project({ Git: { id } });
        return { output: result.message, path: Git.worktrees.find((w) => w.branch === branch)?.path };
      }
      case "worktree-remove":
        if (!p.confirm) throw new Error("Confirm removing the worktree.");
        result = await change({ RemoveWorktree: { path: p.path } }); break;
      case "fetch": result = await change("Fetch"); break;
      case "pull": case "push": case "push-auto":
        if (!p.confirm) throw new Error("Confirm the remote operation.");
        if (p.upstream && p.upstream !== "origin") unsupported("choosing a different push remote");
        result = await change(action === "pull" ? "Pull" : "Push"); break;
      default: unsupported(action);
    }
    return { output: result?.message || "" };
  }
  const readSettings = async () => (await command("Settings")).Settings;
  async function configuration() {
    const cfg = await readSettings(), st = status();
    const configRoot = (st.artifacts_dir || "").replace(/[\\/]session[\\/]artifacts[\\/]?$/, "");
    const home = join(configRoot, "rules");
    return { values: { notify: cfg.notifications ? "system" : null, web_theme: localStorage.getItem("dusk.theme") || "system" },
      mcp: cfg.mcp, skills: cfg.skills.map((s) => ({ ...s, path: join(home, "skills/" + s.name + "/SKILL.md") })), home,
      paths: { config: join(configRoot, "config.yml"), sessions: join(configRoot, "session/state.db") } };
  }
  const checkNumber = (value, lo, hi) => {
    const n = Number(value);
    if (!Number.isSafeInteger(n) || n < lo || n > hi) throw new Error(`Enter a whole number from ${lo} to ${hi}.`);
    return n;
  };
  const presets = [
    ["openai", "OpenAI", "openai", "https://api.openai.com/v1"], ["anthropic", "Anthropic", "anthropic", "https://api.anthropic.com/v1"],
    ["google", "Google Gemini", "google", "https://generativelanguage.googleapis.com/v1beta"],
    ["ollama", "Ollama", "openai_compatible", "http://localhost:11434/v1"],
    ["lmstudio", "LM Studio", "openai_compatible", "http://localhost:1234/v1"], ["custom", "Custom", "openai_compatible", ""],
  ].map(([id, name, kind, api_base]) => ({ id, name, kind, config: { provider: kind === "anthropic" ? "anthropic" : "openai-chat",
    kind, api_base, auth: ["ollama", "lmstudio"].includes(id) ? "none" : "api_key" } }));
  const storedModels = () => JSON.parse(localStorage.getItem("dusk.workbench.models") || "{}");
  function rememberModel(id, model) {
    const choices = storedModels();
    if (model) choices[id] = model; else delete choices[id];
    localStorage.setItem("dusk.workbench.models", JSON.stringify(choices));
  }
  async function connections() {
    const { Providers } = await command({ Provider: { name: null } });
    const current = status().model || Providers.current || "";
    const active = current.split("/")[0], selected = storedModels();
    return { active, presets, items: Providers.providers.map((p) => ({ id: p.name, name: p.name, enabled: p.enabled,
      model: p.name === active ? current.slice(active.length + 1) : selected[p.name] || "",
      error: p.models?.Err || "" })) };
  }
  async function saveConnection(p) {
    if (p.operation === "delete") {
      if (!p.confirm) throw new Error("Confirm removing the connection.");
      await settings({ RemoveProvider: { name: p.id } }); rememberModel(p.id, null); return { id: p.id };
    }
    if (p.operation === "key") {
      const { Provider } = await settings({ ReconnectProvider: { name: p.id, api_key: p.key || null } });
      if (Provider.models.Err) throw new Error(Provider.models.Err);
      return { id: p.id };
    }
    if (p.operation === "activate") {
      if (!p.model?.trim()) throw new Error("Choose or enter a model ID.");
      await command({ Model: { name: p.id + "/" + p.model.trim(), thread_id: null } });
      rememberModel(p.id, p.model.trim()); return { id: p.id };
    }
    if (p.operation !== "add") unsupported("this connection setting");
    await settings({ Connect: { kind: p.kind, base_url: p.address.trim(), api_key: p.key || null, name: p.name.trim() } });
    return { id: p.name.trim() };
  }
  // Shell-style quoting for the MCP command and KEY=VALUE fields. Never evaluate these strings.
  function words(input) {
    const out = []; let part = "", quote = "", escaped = false, started = false;
    for (const c of input || "") {
      if (escaped) { part += c; escaped = false; }
      else if (c === "\\" && quote !== "'") { escaped = true; started = true; }
      else if (quote) { if (c === quote) quote = ""; else part += c; }
      else if (c === "'" || c === '"') { quote = c; started = true; }
      else if (/\s/.test(c)) { if (started) out.push(part); started = false; part = ""; }
      else { part += c; started = true; }
    }
    if (quote || escaped) throw new Error("Check the quotation marks and trailing backslashes.");
    if (started) out.push(part);
    return out;
  }
  async function writeMcp(p) {
    const old = (await catalog("McpServers")).Mcp.find((s) => s.name === p.name)?.name || null;
    let text = "";
    if (!p.remove) {
      const pairs = words(p.pairs_line).map((pair) => {
        const i = pair.indexOf("="); if (i <= 0) throw new Error("Enter environment variables as NAME=VALUE.");
        return [pair.slice(0, i), pair.slice(i + 1)];
      });
      const [command, ...args] = words(p.command_line);
      if (!p.url && !command) throw new Error("Enter the command or address of the MCP server.");
      const target = p.url ? { url: p.url, headers: Object.fromEntries(pairs) } : { command, args, env: Object.fromEntries(pairs) };
      text = JSON.stringify({ [p.name]: target });
    }
    await catalog({ SaveMcpServer: { old, text } });
    return configuration();
  }
  // Dusk sends ordered PTY bytes to the native client. Keep enough scrollback to
  // rebuild a FreeHand terminal tab, including when a multibyte character spans frames.
  const terms = new Map(), limit = 128 * 1024;
  function terminalRecord(id) {
    if (!terms.has(id)) terms.set(id, { id, decoder: new TextDecoder(), start: 0, text: "", exit: null });
    return terms.get(id);
  }
  window.dusk.subscribe((event) => {
    const bytes = event?.Terminal, end = event?.TerminalClosed;
    if (bytes || end) {
      const t = terminalRecord((bytes || end).id);
      t.text += bytes ? t.decoder.decode(Uint8Array.from(bytes.data), { stream: true }) : t.decoder.decode();
      if (end) t.exit = end.code ?? "signal";
      if (t.text.length > limit) { t.start += t.text.length - limit; t.text = t.text.slice(-limit); }
    }
  });
  const termView = (t, after) => ({ id: t.id, name: t.name, cwd: t.cwd, exit: t.exit,
    cursor: t.start + t.text.length, reset: after < t.start, output: t.text.slice(Math.max(0, after - t.start)) });
  async function terminals(p, post) {
    if (!window.duskNative) throw new Error("The terminal is available in the Dusk desktop application.");
    if (!post && p.id) {
      const t = terms.get(p.id);
      return { items: t && t.session === p.session ? [termView(t, Number(p.after || 0))] : [] };
    }
    if (!post) return { items: [...terms.values()].filter((t) => t.session === p.session).map((t) => termView(t, Infinity)) };
    const send = (op) => request({ Terminal: op });
    const input = async (id, value) => {
      const bytes = new TextEncoder().encode(value);
      for (let i = 0; i < bytes.length; i += 16384)
        await send({ Input: { id, data: Array.from(bytes.subarray(i, i + 16384)) } });
    };
    if (p.action === "start") {
      const cwd = await place(p);
      const { Text: id } = await send({ Open: { cwd, rows: 24, cols: 80 } });
      const t = terminalRecord(id);
      Object.assign(t, { session: p.session, cwd, name: p.name || "" });
      if (p.command) await input(id, p.command + "\r");
      return termView(t, 0);
    }
    const t = terms.get(p.id);
    if (!t || t.session !== p.session) throw new Error("This terminal has closed.");
    if (p.action === "input") await input(t.id, p.text);
    else if (p.action === "resize") await send({ Resize: { id: t.id, rows: p.rows, cols: p.cols } });
    else if (p.action === "close") { await send({ Close: { id: t.id } }); terms.delete(t.id); }
    else unsupported("terminal " + p.action);
    return {};
  }
  async function scriptList(p, post) {
    const dir = await place(p), key = "freehand.scripts." + dir;
    if (post) {
      if (!Array.isArray(p.items) || p.items.some((s) => typeof s.command !== "string" || typeof s.name !== "string"))
        throw new Error("Each script needs a name and command.");
      localStorage.setItem(key, JSON.stringify(p.items));
    }
    return { items: JSON.parse(localStorage.getItem(key) || "[]") };
  }
  async function allSessions() {
    const state = await window.duskChat.route("/api/state");
    const all = [...(state.pinned || []), ...(state.no_project?.sessions || []), ...state.projects.flatMap((p) => p.sessions)];
    return [...new Map(all.filter((s) => s?.id).map((s) => [s.id, s])).values()];
  }
  async function route(path, body) {
    const { pathname, searchParams } = new URL(path, location.href);
    const p = { ...Object.fromEntries(searchParams), ...body };
    const session = /^\/api\/sessions\/([^/]+)\/(changes|file-info|file-preview|file-action|revert-files)$/.exec(pathname);
    if (session) {
      const [, sid, action] = session;
      if (action === "changes") return changed(sid, p);
      if (action === "revert-files") unsupported(action);
      const path = await filename(sid, p.path), name = base(path);
      const native = window.duskNative;
      if (action === "file-action") {
        if (!native?.fileAction) unsupported(p.action);
        await native.fileAction(path, p.action, p.editor || "code");
        return {};
      }
      const info = { name, path, can_open: false, can_edit: !!native?.fileAction && !image(path) && !/\.pdf$/i.test(path),
        reveal_label: native?.fileAction ? (window.freehandDesktop?.platform === "darwin" ? "Show in Finder" : "Show in file manager") : "" };
      if (action === "file-info") return info;
      if (image(path)) return { ...info, kind: "image" };
      if (/\.pdf$/i.test(path)) return { ...info, kind: "pdf" };
      const { File } = await project({ ReadFile: { path } });
      if (/\.(csv|tsv)$/i.test(path)) {
        return { ...info, kind: "csv", size: File.stamp.bytes, ...delimited(File.text, /\.tsv$/i.test(path) ? "\t" : ",") };
      }
      return { ...info, kind: /\.html?$/i.test(path) ? "html" : "text", text: File.text, size: File.stamp.bytes };
    }
    if (pathname === "/api/settings") {
      if (body) {
        if (p.key === "notify") await settings({ Switch: { switch: "Notifications", on: p.value === "system" } });
        else if (p.key === "web_theme") localStorage.setItem("dusk.theme", p.value);
        else unsupported(p.key);
      }
      return configuration();
    }
    if (pathname === "/api/mcp" && body) return writeMcp(p);
    const probe = /^\/api\/mcp\/([^/]+)\/tools$/.exec(pathname);
    if (probe) {
      const server = (await catalog("McpServers")).Mcp.find((s) => s.name === decodeURIComponent(probe[1]));
      if (!server) throw new Error("This MCP server was removed.");
      if (server.state?.Failed) throw new Error(server.state.Failed);
      if (typeof server.state === "string") throw new Error("MCP server is " + server.state.toLowerCase() + ".");
      return { tools: server.tools };
    }
    if (pathname === "/api/files") {
      const prefix = p.q || "", end = prefix.lastIndexOf("/") + 1;
      const directory = prefix.slice(0, end);
      const entries = await files({ cwd: p.cwd, path: directory });
      return { files: entries.items.map((e) => directory + e.name + (e.directory ? "/" : ""))
        .filter((name) => name.toLowerCase().startsWith(prefix.toLowerCase())).slice(0, 60) };
    }
    if (!pathname.startsWith("/api/workbench/")) return;
    const which = pathname.slice("/api/workbench/".length);
    switch (which) {
      case "files": return files(p);
      case "git-summary": return git(p, true);
      case "git": return body ? mutateGit(p) : git(p, false);
      case "git-commit": {
        const { id } = await saved(p);
        return (await project({ CommitPatch: { id, commit: p.commit } })).CommitPatch;
      }
      case "git-diff": {
        const { id } = await saved(p);
        const { Diff } = await project({ Diff: { id, path: p.path } });
        return { patch: Diff.map(patchFor).join("\n") };
      }
      case "scripts": return scriptList(p, !!body);
      case "terminal": case "terminals": return terminals(p, !!body);
      case "tasks": return { items: await allSessions() };
      case "usage": {
        // Include the comparison year as well as the current year's chart.
        const since_ms = Date.UTC(new Date().getUTCFullYear() - 1, 0, 1);
        const { UsageReport } = await request({ UsageReport: { since_ms } });
        return { items: UsageReport.map(row => ({
          updated: row.day_ms / 1000, model: row.provider ? row.provider + "/" + row.model : row.model,
          service: row.provider, calls: row.calls, unpriced: row.unpriced_calls,
          input: row.prompt_tokens, output: row.completion_tokens, cost: row.cost_micro_usd / 1e6,
        })) };
      }
      case "workspaces": {
        const [{ Projects }, chats] = await Promise.all([project("List"), allSessions()]);
        return { items: Projects.map((pr) => ({ ...pr, path: pr.dir, owners: chats.filter((s) => same(s.cwd, pr.dir)) })) };
      }
      case "health": return (await request("SystemReport")).System;
      case "advanced": {
        if (body) {
          const v = p.values;
          if (v.model_timeout_seconds !== undefined) await settings({ ModelTimeout: checkNumber(v.model_timeout_seconds, 5, 3600) });
          if (v.max_attempts !== undefined) await settings({ MaxAttempts: checkNumber(v.max_attempts, 1, 20) });
          if (v.auto_compact_percent !== undefined) await settings({ AutoCompactPercent: checkNumber(v.auto_compact_percent, 60, 80) });
          if (typeof v.auto_compact === "boolean") await settings({ Switch: { switch: "AutoCompact", on: v.auto_compact } });
        }
        return { values: await readSettings() };
      }
      case "limits": {
        const st = status(), windows = st.limits?.plan || [];
        return { items: windows.length ? [{ id: st.model?.split("/")[0], name: st.model?.split("/")[0],
          state: "ok", service: st.model?.split("/")[0], windows: windows.map((w) => ({ ...w, resets_at: w.resets_in == null ? null : Date.now() / 1000 + w.resets_in })) }] : [] };
      }
      case "connections": return connections();
      case "connection": return saveConnection(p);
      case "connection-models": {
        const { Provider } = await settings({ CheckProvider: { Saved: { name: p.id } } });
        if (Provider.models.Err) throw new Error(Provider.models.Err);
        return { models: Provider.models.Ok.map((m) => m.id), metadata: Object.fromEntries(Provider.models.Ok.map((m) => [m.id, m])) };
      }
      case "signin": {
        const { Text } = await settings("SignInChatGpt");
        return { url: Text };
      }
      case "skills": {
        const cfg = await readSettings();
        return { items: cfg.skills.map((s) => ({ ...s, path: s.name })) };
      }
      case "skill": {
        if (p.remove) unsupported("deleting skill files");
        if (!body) return (await catalog({ Skill: { name: p.name } })).Node;
        return (await catalog({ SaveSkill: { name: p.name, text: p.text } })).Node;
      }
      case "trash": case "purge": case "restore": case "state": return;
      default: unsupported(which);
    }
  }
  window.duskWorkbench = { route, fileURL };
})();

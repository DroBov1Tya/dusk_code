// Translate the Compact conversation UI's data contracts into Dusk core requests.
// The core owns the messages, permissions, project paths and model choices.
(() => {
  "use strict";
  const chats = new Map();
  const records = new Map();
  let listening = false;
  let active = null;
  let projects = [];
  let lastShell = 0;
  let nextQueued = 0;
  const efforts = ["low", "medium", "high", "xhigh", "max"];
  const commandList = [
    ["compact", "Compact this chat's context"], ["goal", "Set or show a standing goal"],
    ["fork", "Summarize this chat into a new conversation"], ["graph", "Build the project graph"],
  ].map(([name, description]) => ({name, description}));

  function stored(name) {
    try { return new Set(JSON.parse(localStorage.getItem("dusk.chat." + name) || "[]")); }
    catch { return new Set(); }
  }
  function mark(name, id, on) {
    const values = stored(name);
    if (on) values.add(id); else values.delete(id);
    localStorage.setItem("dusk.chat." + name, JSON.stringify([...values]));
  }
  function unpack(result, name) {
    if (name === "Done" && result === "Done") return;
    if (result && typeof result === "object" && Object.hasOwn(result, name)) return result[name];
    throw new Error(typeof result?.Error === "string" ? result.Error : "Unexpected response from Dusk (" + name + ")");
  }
  async function ask(group, name, args, response) {
    const request = {[group]: args == null ? name : {[name]: args}};
    return unpack(await window.dusk.request(request), response);
  }
  const th = (name, args, response = "Done") => ask("Thread", name, args, response);
  const pr = (name, args, response = "Done") => ask("Project", name, args, response);
  const work = (name, args, response) => ask("Work", name, args, response);
  const command = async (name, args, response) => unpack(await ask("Command", name, args, "Answer"), response);
  const base = (path) => path?.split(/[\\/]/).filter(Boolean).at(-1) || path;
  const status = () => window.dusk.status() || {};
  const workspace = () => status().workspace_dir;
  const effort = (value) => value || "default";
  // Keep secrets hidden at render time. The original text still reaches Dusk and
  // stays available for an explicit export. These are the token families from
  // dusk_protocol::text::keys, including unfinished text at the streaming edge.
  const keyDots = "••••••••••••";
  const namedSecret = /((?:[\w.-]*(?:key|token|secret|password|passwd)[\w.-]*["']?\s*[:=]\s*["']?|\bBearer[ \t]+))([a-zA-Z0-9_+~=-][a-zA-Z0-9_.~+/=-]*)/gi;
  const prefixedKey = /(?<![a-zA-Z0-9_+.\\/-])(sk-(?:proj-|svcacct-|admin-|ant-|or-)?|(?:sk|rk)_(?:live|test)_|pk_live_|github_pat_|gh[pousr]_|glpat-|xo[x][bp]-|xapp-|AKIA|ASIA|AIza|hf_|nvapi-|gsk_|r8_)([a-zA-Z0-9_-]+)/g;
  function randomValue(value) {
    const counts = [/[0-9]/g, /[A-Z]/g, /[a-z]/g].map(re => (value.match(re) || []).length);
    const [digits, upper, lower] = counts;
    const mixed = value.split(/[^a-zA-Z0-9]/).some(s => s.length >= 8 && /\d/.test(s) && /[a-z]/i.test(s));
    return mixed && (upper && lower || digits >= 4 && upper + lower >= 4);
  }
  function mask(text, growing = false) {
    if (typeof text !== "string" || status().hide_keys === false) return text;
    let s = text.replace(/-----BEGIN ([^\n-]*PRIVATE KEY)-----[\s\S]*?(?:-----END \1-----|$)/g,
      (_, kind) => "-----BEGIN " + kind + "-----" + keyDots);
    s = s.replace(prefixedKey, (all, prefix, value, offset) => {
      const aws = prefix === "AKIA" || prefix === "ASIA";
      const minimum = /^(?:gh[pousr]_|hf_)$/.test(prefix) ? 30 : prefix === "github_pat_" ? 22
        : /_(live|test)_$/.test(prefix) || aws ? 16 : prefix === "AIza" ? 35 : 20;
      const accepted = aws ? /^[A-Z\d]{16}$/.test(value) && /\d/.test(value)
        : value.length >= minimum && randomValue(value);
      return accepted || growing && offset + all.length === s.length ? prefix + value.slice(0, 3) + keyDots : all;
    });
    s = s.replace(/(?<![\w.\\/+~-])(eyJ[\w-]*(?:\.[\w-]*){0,2})/g, (jwt, token, at) => {
      return /^eyJ[\w-]{7,}\.eyJ[\w-]{7,}\.[\w-]{10,}$/.test(token) || growing && at + jwt.length === s.length
        ? token.slice(0, 6) + keyDots : jwt;
    });
    return s.replace(namedSecret, (all, label, value, at) => {
      if (value.startsWith("=")) return all;
      return value.length >= 16 && randomValue(value) || growing && at + all.length === s.length
        ? label + value.slice(0, 3) + keyDots : all;
    });
  }
  function modelDefaults() {
    const current = status();
    return {model: current.model || "", reasoning_effort: effort(current.effort), models_scope: "dusk",
      service: (current.model || "").split("/")[0], context_window: current.input_limit || 0};
  }
  function chat(id) {
    if (!chats.has(id)) chats.set(id, {live: {}, approvals: new Map(), messages: new Map(), queued: [],
      shell: null, shared: [], pending: null, stream: null, undo: null});
    return chats.get(id);
  }
  function projectFor(row) {
    const path = row.project;
    if (!path || path === workspace()) return null;
    return path;
  }
  function state(id) {
    const row = records.get(id) || {};
    const c = chat(id);
    return {...modelDefaults(), id, cwd: row.branch?.dir || row.project || workspace(), project: projectFor(row),
      path: projectFor(row), title: mask(row.title || ""), busy: false, stopping: false, steer: true,
      archived: !!row.archived, pinned: stored("pins").has(id), updated: (row.active_at || row.created_at || 0) / 1000,
      asked: (row.active_at || row.created_at || 0) / 1000, context_tokens: 0,
      queued_messages: c.queued.map(({content, ...visible}) => visible), ...c.live};
  }
  function listen() {
    if (!listening) {
      window.dusk.subscribe(receive);
      listening = true;
    }
  }
  function sendEvent(id, event) {
    const c = chats.get(id);
    if (c?.stream) c.stream.emit(event);
    else c?.pending?.push(event);
  }
  function note(id, message) {
    sendEvent(id, {type: "compaction", note: mask(message)});
  }
  function translateUser(message) {
    const pictures = [];
    // Uploaded sources are encoded in the persisted text. Only image-name tags
    // become thumbnails. Other sources stay readable in the message.
    const text = message.content.replace(/<pasted>\n([\s\S]*?)\n<\/pasted>/g, "$1")
      .replace(/<source>([^<>]+)<\/source>/g, (tag, name) => {
        if (/\.(?:png|jpe?g)$/i.test(name)) { pictures.push(encodeURIComponent(name)); return ""; }
        return name;
      });
    return {type: "user", n: message.sequence, at: message.created_at / 1000, text: text.trimEnd(), pictures};
  }
  function toolCall(call) {
    return {call_id: call.id, name: call.name, args: call.arguments || {}};
  }
  function historyOf(id, messages) {
    const c = chat(id);
    const rows = [], calls = new Map();
    c.messages = new Map(messages.map(message => [message.sequence, message.message_id]));
    for (const message of messages) {
      const at = message.created_at / 1000;
      if (message.role === "User" && !message.from_thread_id) rows.push(translateUser(message));
      else if (message.role === "Assistant") {
        if (message.content) rows.push({type: "assistant", text: message.content, at});
        for (const call of message.tool_calls || []) {
          const row = {type: "tool", ...toolCall(call), done: false, at};
          calls.set(call.id, row);
          rows.push(row);
        }
      } else if (message.role === "Tool") {
        const row = calls.get(message.tool_call_id);
        const result = {output: message.content, done: true, status: "finished"};
        if (row) Object.assign(row, result);
        else rows.push({type: "tool", name: "Tool result", args: {}, ...result, at});
      } else if (message.role === "Job" || message.from_thread_id) {
        rows.push({type: "compaction", note: message.content, at});
      }
    }
    return rows;
  }
  async function optionalProjectList(kind, result, fallback) {
    try { return await pr(kind, null, result); }
    catch (err) {
      if (/permission|scope|not allowed|forbidden|access denied/i.test(err.message)) return fallback;
      throw err;
    }
  }
  async function overview(params) {
    listen();
    const [threads, saved, archive] = await Promise.all([th("List", null, "Threads"),
      optionalProjectList("List", "Projects", []), optionalProjectList("Archived", "Archive", {chats: []})]);
    projects = saved;
    const present = new Set([...threads, ...archive.chats].map(row => row.id));
    for (const id of records.keys()) if (!present.has(id)) records.delete(id);
    const trash = stored("trash"), hidden = stored("hidden");
    const pathQuery = params.get("cwd");
    const groups = new Map();
    function group(path, name = base(path) || "No project") {
      if (!groups.has(path)) groups.set(path, {name, path, sessions: [], count: 0, archived: 0});
      return groups.get(path);
    }
    const loose = group(null);
    for (const p of projects) group(p.dir, p.name);
    const pins = [];
    for (const row of threads) {
      if (row.parent_thread_id) continue;
      records.set(row.id, row);
      const s = state(row.id);
      const g = group(s.project);
      g.sessions.push(s);
      g.count++;
      if (s.pinned) pins.push({...s, project: g.name});
    }
    for (const row of archive.chats) {
      records.set(row.id, {id: row.id, project: row.dir, title: row.title, active_at: row.archived_at, archived: true});
      if (!trash.has(row.id)) group(projectFor(records.get(row.id))).archived++;
    }
    for (const g of groups.values()) g.sessions.sort((a, b) => b.updated - a.updated);
    const visible = [...groups.values()].filter(g => g.path && !hidden.has(g.path));
    return {...modelDefaults(), no_project: loose, projects: visible, projects_total: visible.length, pinned: pins,
      efforts, cwd: pathQuery && groups.has(pathQuery) && !hidden.has(pathQuery) ? pathQuery : null,
      home: workspace() || "/", theme: localStorage.getItem("dusk.theme") || "system",
      ready: !!status().model, message_modes: ["steer", "queue"]};
  }
  async function search(params) {
    const data = await overview(params);
    const q = (params.get("q") || "").trim().toLowerCase();
    const found = q.length < 3 ? [] : await th("Search", {text: q}, "Found");
    const excerpts = new Map(found.map(hit => [hit.thread_id, hit.snippet]));
    const hits = [], trash = stored("trash");
    for (const row of records.values()) {
      if (trash.has(row.id) || row.parent_thread_id) continue;
      const s = state(row.id);
      if (!s.title.toLowerCase().includes(q) && !excerpts.has(s.id)) continue;
      hits.push({...s, project: base(s.project) || "No project", line: mask(excerpts.get(s.id))});
    }
    return {hits: hits.sort((a, b) => b.updated - a.updated), projects: data.projects.filter(p => p.name.toLowerCase().includes(q))};
  }
  async function open(id) {
    listen();
    if (!records.has(id)) await overview(new URLSearchParams());
    const c = chat(id);
    // A second navigation can supersede an open before Compact attaches its
    // stream. Background chats must not keep accumulating undelivered deltas.
    for (const other of chats.values()) other.pending = null;
    c.pending = [];
    const messages = await th("Messages", {thread_id: id}, "Messages");
    const history = historyOf(id, messages);
    c.questions = [];
    // Questions can outlive the turn that asked them. Read unanswered asks back
    // after a reload, including batches waiting for one combined reply.
    for (const m of messages) {
      if (m.role === "User" && !m.from_thread_id) c.questions = [];
      for (const call of m.tool_calls || []) {
        if (call.name === "ask_user" && Array.isArray(call.arguments?.options))
          c.questions.push(call.arguments);
      }
    }
    c.answers = [];
    if (!records.get(id)?.archived) {
      await th("Resume", {thread_id: id, cwd: state(id).cwd}, "Opened");
      c.ended = false;
      await th("Seen", {thread_id: id});
    }
    return {history, state: state(id)};
  }
  function stream(id) {
    listen();
    const c = chat(id);
    const instance = {
      readyState: 1,
      emit(ev) { this.onmessage?.({data: JSON.stringify(ev)}); },
      close() {
        this.readyState = 2;
        if (c.stream === this) c.stream = null;
        if (active === this) { active = null; clearPrompt(); }
      }
    };
    active?.close();
    active = instance;
    c.stream = instance;
    instance.id = id;
    queueMicrotask(() => {
      if (active !== instance) return;
      instance.emit({type: "hello", state: state(id)});
      for (const ev of c.pending || []) instance.emit(ev);
      c.pending = null;
      showPrompt(id);
    });
    return instance;
  }
  function receive(event) {
    if (event.Ended) {
      const c = chats.get(event.Ended.thread_id);
      if (c) { c.ended = true; c.live.busy = false; }
      return;
    }
    if (event.Thread) apply(event.Thread.thread_id, event.Thread.event);
  }
  function apply(id, event, agent = null) {
    const c = chat(id);
    const [kind, v] = typeof event === "string" ? [event, null] : Object.entries(event)[0];
    const emit = (type, data = {}) => sendEvent(id, {type, ...data});
    const change = (values) => Object.assign(c.live, values);
    if (kind === "Subagent") { apply(id, v.event, v.thread_id); return; }
    if (kind === "Approval" || kind === "ApprovalClosed") {
      if (kind === "Approval") c.approvals.set(v.id, {request: v, agent});
      else c.approvals.delete(v.id);
      showPrompt(id);
      return;
    }
    if (agent) return;
    switch (kind) {
      case "ModelSelected":
        change({model: v.name, context_window: v.input_limit, service: v.name.split("/")[0], reasoning_effort: effort(v.effort)});
        emit("flags", {state: state(id)}); break;
      case "TitleChanged":
        if (records.has(id)) records.get(id).title = v.title;
        emit("title", {title: mask(v.title)}); break;
      case "TurnStarted": case "TurnWaiting": case "TurnRunning":
        if (kind === "TurnRunning" && c.pending) c.joinedMidTurn = v.turn_id;
        change({busy: true, since: v.started_at / 1000});
        emit("flags", {state: state(id)});
        if (kind === "TurnStarted") {
          c.suggestion = null;
          change({suggestion_turn: null, next_question: false});
          emit("model_call");
        }
        break;
      case "UserMessage": {
        if (c.questions?.length && !v.from_thread_id) {
          c.questions = []; c.answers = []; showPrompt(id);
        }
        c.messages.set(v.sequence, v.message_id);
        const index = c.queued.findIndex(item => item.content === v.content);
        const item = index < 0 ? null : c.queued.splice(index, 1)[0];
        emit("user", {...translateUser(v), queue_id: item?.id});
        if (item) emit("queue_changed", {state: state(id)});
        break;
      }
      case "FromAgent": case "FromJob": note(id, v.content); break;
      case "Model":
        if (Object.hasOwn(v, "Text")) emit("text", {delta: v.Text});
        else if (Object.hasOwn(v, "Finished")) emit("block_end");
        break;
      case "ToolStarted": emit("tool_start", toolCall(v)); break;
      case "ToolFinished": emit("tool_end", {call_id: v.call_id, ok: !v.result.is_error, status: v.result.is_error ? "failed" : "finished", output: v.result.content}); break;
      case "Tokens":
        change({context_tokens: v.tokens.context, context_window: v.limit,
          cost: v.tokens.cost_micro_usd ? "$" + (v.tokens.cost_micro_usd / 1e6).toFixed(4) : ""});
        emit("flags", {state: state(id)}); break;
      case "TurnProgress":
        change({cost: v.cost_micro_usd ? "$" + (v.cost_micro_usd / 1e6).toFixed(4) : c.live.cost});
        break;
      case "TurnFailed": c.failure = v.error; if (!c.live.busy) note(id, v.error); break;
      case "Failed": case "NoModel": case "Rejected": {
        const reason = kind === "NoModel" ? "Choose a model in Settings before resending." : v?.reason || v;
        if (c.undo) c.undo.reject(new Error(reason)); else note(id, reason);
        change({busy: false}); emit("flags", {state: state(id)}); break;
      }
      case "Question":
        c.questions ??= [];
        if (!c.questions.some(q => q.question === v.question)) c.questions.push(v);
        showPrompt(id);
        break;
      case "TurnFinished":
        change({busy: false, stopping: false});
        if (v.status !== "Completed") {
          c.questions = []; c.answers = []; showPrompt(id);
        }
        emit("turn_end", {state: state(id), status: {Completed: "done", Interrupted: "interrupted", Failed: "error"}[v.status],
          summary: mask(v.error_message || c.failure || ""), kept: true});
        c.failure = null;
        if (c.joinedMidTurn === v.turn_id && c.stream && v.status === "Completed") {
          c.joinedMidTurn = null;
          const current = c.stream;
          // Text already streamed before this tab joined is not in the snapshot
          // until Dusk commits the completed reply. Reconcile once it is saved.
          th("Messages", {thread_id: id}, "Messages").then(messages => {
            if (c.stream === current && !c.live.busy)
              emit("external", {history: historyOf(id, messages), state: state(id)});
          }).catch(() => {});
        }
        break;
      case "Idle": change({busy: false, stopping: false}); emit("idle", {state: state(id)}); break;
      case "CompactionStarted": emit("compaction_start"); break;
      case "CompactionFinished": note(id, "Context compacted"); break;
      case "NextSuggested":
        c.suggestion = v.text;
        change({suggestion_turn: (c.live.suggestion_turn || 0) + 1, next_question: true});
        emit("flags", {state: state(id)});
        emit("suggestion", {turn: c.live.suggestion_turn, status: "ready", text: v.text});
        break;
      case "Undone": if (c.undo) c.undo.resolve(v.text); break;
      case "Forked":
        if (!c.forkRequested) break;
        c.forkRequested = false;
        th("Fork", {summary: v.summary, cwd: state(id).cwd}, "Opened")
          .then(({thread_id}) => { if (active?.id === id) location.hash = thread_id; })
          .catch(error => note(id, error.message));
        break;
      case "Goal": if (v.note) note(id, v.note); break;
      case "GoalEvaluated": note(id, v.reason); break;
      case "Retrying": note(id, "Retry " + v.attempt + ": " + v.error); break;
      case "OutputLimitReached": note(id, "The model reached its output limit."); break;
      case "AnswerCut": case "CompactionFailed": note(id, v.error); break;
      case "ContextTooLarge": note(id, "Context needs " + v.tokens + " tokens of " + v.limit + " available. Compact the chat or choose another model."); break;
      case "LocalUnsent": note(id, "Saved as unsent: " + v.content); break;
    }
  }

  // Dusk approvals are richer than the Compact event format. Render the entire
  // request, including every batch step and the exact patch, at the composer.
  let promptNode = null;
  function clearPrompt() { promptNode?.remove(); promptNode = null; }
  function node(tag, label, cls) {
    const el = document.createElement(tag);
    if (label != null) el.textContent = label;
    if (cls) el.className = cls;
    return el;
  }
  function showPrompt(id) {
    if (active?.id !== id) return;
    const c = chat(id);
    const entry = c.approvals.values().next().value;
    const question = c.questions?.[0];
    const identity = entry || question;
    if (identity && promptNode?.identity === identity) return;
    clearPrompt();
    if (!identity) return;
    const form = node("form", null, "dusk-prompt");
    const body = node("div", null, "dusk-prompt-body");
    const actions = node("div", null, "dusk-prompt-actions");
    const composer = document.getElementById("composer");
    if (!composer) return;
    form.identity = identity;
    form.onsubmit = event => event.preventDefault();
    form.setAttribute("aria-label", entry ? "Approval required" : "Question");
    const heading = node("h3", entry ? "Approval required" : question.question);
    const feedback = node("p");
    feedback.setAttribute("role", "status");
    body.append(heading);
    function action(label, run) {
      const button = node("button", label, "btn");
      button.type = "button";
      button.onclick = async () => {
        for (const b of form.querySelectorAll("button")) b.disabled = true;
        try { await run(); }
        catch (e) {
          feedback.textContent = e.message;
          for (const b of form.querySelectorAll("button")) b.disabled = false;
        }
      };
      actions.append(button);
    }
    if (entry) {
      const req = entry.request;
      const describe = obj => {
        const [type, data] = Object.entries(obj)[0];
        return type + " — " + Object.entries(data).map(([name, value]) =>
          name + ": " + (typeof value === "string" ? value : JSON.stringify(value))).join("\n");
      };
      if (entry.agent) body.append(node("p", "Agent " + entry.agent));
      body.append(node("pre", describe(req.request)));
      for (const step of req.steps || []) body.append(node("pre", step.number + ". " + describe(step.request)
        + (step.allowed ? "\nAlready allowed" : "")));
      if (req.diff != null) body.append(node("pre", req.diff));
      const decide = async decision => {
        await th("Approve", {thread_id: id, id: req.id, decision}, "Waiting");
        c.approvals.delete(req.id);
        showPrompt(id);
      };
      action("Deny", () => decide("Deny"));
      action("Allow once", () => decide("Once"));
      if (req.session) action("Allow for this session · " + req.session, () => decide("Session"));
    } else {
      const options = question.options.map((option, i) => {
        const label = node("label", null, "dusk-prompt-option");
        const field = node("input");
        field.type = question.multiple ? "checkbox" : "radio";
        field.name = "dusk-answer";
        field.value = i;
        label.append(field, node("span", option));
        body.append(label);
        return field;
      });
      const own = node("input", null, "dusk-prompt-answer");
      own.placeholder = "Your answer"; own.setAttribute("aria-label", "Your answer");
      actions.append(own);
      action("Answer", async () => {
        const chosen = options.filter(field => field.checked).map(field => question.options[field.value]);
        if (own.value.trim()) chosen.push(own.value.trim());
        if (!chosen.length) throw new Error("Choose an answer or write your own.");
        c.answers ??= [];
        const answer = "QUESTION: " + question.question + "\nANSWER: " + chosen.join("; ");
        if (c.questions.length === 1) {
          await th("Send", {thread_id: id, text: [...c.answers, answer].join("\n\n"), now: false});
          c.answers = [];
        } else c.answers.push(answer);
        c.questions.shift();
        showPrompt(id);
      });
    }
    form.append(body, actions, feedback);
    composer.before(form);
    promptNode = form;
  }

  async function models(id) {
    const result = await command("Model", {thread_id: id, name: null}, "Providers");
    const names = result.providers.filter(p => p.enabled !== false)
      .flatMap(p => (p.models.Ok || []).map(m => p.name + "/" + m.id));
    if (result.current && !names.includes(result.current)) names.unshift(result.current);
    return {current: result.current, models: names, models_scope: "dusk"};
  }
  async function configure(id, body) {
    const c = chat(id);
    if (body.key === "model") {
      const result = await command("Model", {thread_id: id, name: body.value}, "ModelSwitched");
      c.live.model = result.name;
      c.live.service = result.name.split("/")[0];
    } else if (body.key === "reasoning_effort") {
      const result = await command("Effort", {thread_id: id, level: body.value || "default"}, "Effort");
      c.live.reasoning_effort = effort(result.current);
    } else throw new Error("Dusk does not expose this setting per conversation.");
    return {state: state(id)};
  }
  async function create(body) {
    let cwd = body.cwd || workspace();
    if (!cwd) throw new Error("Waiting for the Dusk workspace location. Please retry.");
    if (body.worktree) {
      const project = projects.find(p => p.dir === cwd);
      if (!project) throw new Error("Add this checkout as a project before creating a worktree.");
      const {branch, base} = body.worktree;
      await pr("Repository", {id: project.id, request: {AddWorktree: {branch, base}}}, "GitDone");
      const git = await pr("Git", {id: project.id}, "Git");
      const tree = git.worktrees.find(t => t.branch === branch);
      if (!tree) throw new Error("Dusk created the worktree but did not report its location.");
      cwd = tree.path;
      // Dusk serves its file and Git panes by saved-project ID.
      const saved = await pr("List", null, "Projects");
      if (!saved.some(p => p.dir === cwd))
        await pr("Save", {id: null, name: base(cwd), description: "", dir: cwd}, "Project");
    }
    const {thread_id: id} = await th("New", {cwd, approvals: null}, "Opened");
    records.set(id, {id, project: cwd, created_at: Date.now()});
    return {id};
  }
  async function savedProject(body) {
    const path = body.path;
    if (body.remove) { mark("hidden", path, true); return {path}; }
    const existing = (await pr("List", null, "Projects")).find(p => p.dir === path);
    const added = existing || await pr("Save", {id: null, name: base(path), description: "", dir: path}, "Project");
    mark("hidden", added.dir, false);
    return {path: added.dir};
  }
  async function message(id, body) {
    const c = chat(id);
    if (state(id).archived) throw new Error("Restore this conversation before sending a message.");
    if (c.ended) {
      await th("Resume", {thread_id: id, cwd: state(id).cwd}, "Opened");
      c.ended = false;
    }
    const tags = [];
    for (const img of body.images || []) {
      const bytes = Array.from(atob(img.data), ch => ch.charCodeAt(0));
      tags.push(await work("UploadPicture", {thread_id: id, name: img.name, bytes}, "Text"));
    }
    for (const picture of body.pictures || []) tags.push("<source>" + decodeURIComponent(picture) + "</source>");
    const attached = c.shared.slice();
    const text = [body.text, ...tags, ...attached].filter(Boolean).join("\n");
    const queued = !!state(id).busy;
    const item = queued ? {id: String(++nextQueued), text: body.text, mode: body.mode, images: body.images || [], content: text} : null;
    if (item) c.queued.push(item);
    const forking = /^\/fork(?:\s|$)/.test(text);
    if (forking) c.forkRequested = true;
    try { await th("Send", {thread_id: id, text, now: queued && body.mode === "steer"}); }
    catch (error) {
      if (item) c.queued = c.queued.filter(q => q !== item);
      if (forking) c.forkRequested = false;
      throw error;
    }
    if (item) sendEvent(id, {type: "queue_changed", state: state(id)});
    c.shared.splice(0, attached.length);
    return {result: queued ? "queued" : "sent"};
  }
  async function context(id) {
    const report = await command("Context", {thread_id: id}, "Context");
    const parts = report.sections.filter(s => s.category);
    const items = (parts.length ? parts : report.sections).map(s => ({
      kind: /user/i.test(s.name) ? "user" : /assistant/i.test(s.name) ? "assistant" : /result/i.test(s.name) ? "result"
        : /tool/i.test(s.name) ? "call" : "note",
      tokens: s.tokens, preview: [s.name, ...s.items.map(([name, n]) => name + " (" + n + ")")].join(" · ")}));
    return {tokens: report.total, window: report.limit, items, path: null};
  }
  async function archived(params) {
    const {chats} = await pr("Archived", null, "Archive");
    const path = params.get("path");
    const trash = stored("trash");
    const hits = chats.filter(s => !trash.has(s.id) && projectFor({project: s.dir}) === path)
      .map(s => ({id: s.id, title: s.title, updated: s.archived_at / 1000}));
    return {hits};
  }
  async function archiveChat(id) {
    const args = {thread_id: id};
    const effect = await th("ArchiveEffect", args, "ArchiveEffect");
    const affected = [["turn", effect.turns], ["team", effect.teams], ["background job", effect.jobs]]
      .filter(([, count]) => count > 0).map(([name, count]) => count + " " + name + (count === 1 ? "" : "s"));
    if (affected.length && !window.confirm("Archiving this conversation will stop " + affected.join(", ") + ". Continue?"))
      throw new Error("Conversation kept open.");
    await th("Archive", args);
  }
  async function flag(id, body) {
    if (body.name === "pinned") mark("pins", id, body.on);
    else if (body.name === "archived") {
      if (body.on) await archiveChat(id); else await th("Unarchive", {thread_id: id});
      if (records.has(id)) records.get(id).archived = body.on;
      if (!body.on) {
        mark("trash", id, false);
        if (active?.id === id) await th("Resume", {thread_id: id, cwd: state(id).cwd}, "Opened");
      }
    } else throw new Error("Unknown session flag");
    return {state: state(id)};
  }
  async function trashRoute(action, body) {
    const ids = stored("trash");
    if (action === "trash") {
      const archive = await pr("Archived", null, "Archive");
      return {items: archive.chats.filter(s => ids.has(s.id)).map(s => ({...s, cwd: s.dir}))};
    }
    if (!ids.has(body.id)) throw new Error("This conversation is not in the trash.");
    if (action === "restore") await th("Unarchive", {thread_id: body.id});
    else {
      if (body.confirm !== body.id) throw new Error("Confirm the conversation to delete.");
      const archive = await pr("Archived", null, "Archive");
      if (!archive.chats.some(s => s.id === body.id)) throw new Error("The conversation was already restored.");
      await th("Delete", {thread_id: body.id});
      records.delete(body.id); chats.delete(body.id); mark("pins", body.id, false);
    }
    mark("trash", body.id, false);
    return {id: body.id};
  }
  async function shell(id, body) {
    const c = chat(id);
    if (c.shell) throw new Error("A shell command is already running.");
    const run = ++lastShell;
    c.shell = run;
    sendEvent(id, {type: "shell_start", command: body.command});
    try {
      const output = await th("RunCommand", {thread_id: id, command: body.command, run}, "Text");
      if (body.share) c.shared.push("User ran: " + body.command + "\n" + output);
      const exit = /^exit code: (-?\d+|none)\b/.exec(output);
      const rc = exit?.[1] === "none" ? "signal" : exit ? Number(exit[1]) : "unknown";
      sendEvent(id, {type: "shell", command: body.command, output, shared: body.share, rc});
    } catch (error) {
      sendEvent(id, {type: "shell", command: body.command, output: error.message, shared: false, rc: 1});
      throw error;
    } finally { c.shell = null; }
    return {};
  }
  async function rewind(id, body) {
    if (body.what !== "conversation") throw new Error("Dusk supports rewinding the conversation only.");
    const c = chat(id);
    if (c.live.busy || c.undo) throw new Error("Wait for the current action to finish.");
    const before = await th("Messages", {thread_id: id}, "Messages");
    if (!before.some(m => m.role === "User" && m.sequence === body.n)) throw new Error("Message not found.");
    let timer;
    const done = new Promise((resolve, reject) => {
      c.undo = {resolve, reject};
      timer = setTimeout(() => reject(new Error("Still waiting for Dusk. Reopen this chat to check its history.")), 15000);
    });
    try {
      const [, text] = await Promise.all([th("Send", {thread_id: id, text: "/undo " + body.n, now: false}), done]);
      const user = translateUser({content: text});
      return {history: historyOf(id, await th("Messages", {thread_id: id}, "Messages")), state: state(id),
        text: user.text, pictures: user.pictures, conversation: true, files: 0};
    } finally { clearTimeout(timer); c.undo = null; }
  }
  async function route(path, body) {
    const url = new URL(path, location.origin);
    const p = url.pathname;
    if (p === "/api/state") return overview(url.searchParams);
    if (p === "/api/ping") { await th("List", null, "Threads"); return {}; }
    if (p === "/api/commands") return {commands: commandList};
    if (p === "/api/projects" && body) return savedProject(body);
    if (p === "/api/search") return search(url.searchParams);
    if (p === "/api/sessions" && body) return create(body);
    if (p === "/api/archived") return archived(url.searchParams);
    if (p === "/api/models") return models(null);
    const trash = /^\/api\/workbench\/(trash|restore|purge)$/.exec(p);
    if (trash) return trashRoute(trash[1], body);
    const m = /^\/api\/sessions\/([^/]+)(?:\/([^/]+))?$/.exec(p);
    if (!m) return undefined;
    const id = decodeURIComponent(m[1]), action = m[2];
    const args = {thread_id: id};
    if (!action) return open(id);
    switch (action) {
      case "message": return message(id, body);
      case "config": return configure(id, body);
      case "models": return models(id);
      case "context": return context(id);
      case "flag": return flag(id, body);
      case "title":
        await th("Rename", {...args, title: body.title});
        if (records.has(id)) records.get(id).title = body.title;
        return {state: state(id)};
      case "delete":
        if (!records.get(id)?.archived) await archiveChat(id);
        mark("trash", id, true);
        return {};
      case "interrupt": {
        const c = chat(id);
        if (c.shell) await th("StopRun", {...args, run: c.shell});
        else await th("Cancel", args);
        return {};
      }
      case "unqueue": {
        // The core can withdraw only its newest item. The old browser's local queue
        // has no message ID to select a different item safely.
        const item = chat(id).queued.at(-1);
        if (!item || body.queue_id !== item.id)
          throw new Error("Only the latest queued message from this window can be withdrawn.");
        const result = await th("Unqueue", args, "Unqueued");
        if (result == null) throw new Error("Dusk has already started this message.");
        if (result === item.content) chat(id).queued = chat(id).queued.filter(q => q !== item);
        return {text: result === item.content ? item.text : result, state: state(id)};
      }
      case "shell": return shell(id, body);
      case "branch": {
        const c = chat(id);
        if (!c.messages.has(body.n)) historyOf(id, await th("Messages", args, "Messages"));
        const message_id = c.messages.get(body.n);
        if (!message_id) throw new Error("The selected message no longer exists.");
        const result = await th("ForkAt", {...args, message_id, cwd: state(id).cwd}, "Opened");
        return {id: result.thread_id};
      }
      case "rewind-preview": return {off: "Dusk rewinds messages. Changes on disk stay in place.", files: []};
      case "rewind": return rewind(id, body);
      case "suggestion": {
        const text = chat(id).suggestion;
        return {turn: body.turn, status: !body.cancel && text ? "ready" : "none", text};
      }
      default: return undefined;
    }
  }

  async function picture(id, encoded) {
    const bytes = await work("SourcePicture", {thread_id: id, name: decodeURIComponent(encoded), source_id: null}, "Picture");
    return new Blob([Uint8Array.from(bytes)], {type: bytes[0] === 255 ? "image/jpeg" : "image/png"});
  }
  async function renderPicture(image, id, name) {
    try {
      const blob = await picture(id, name);
      const reader = new FileReader();
      reader.onload = () => { image.src = String(reader.result); };
      reader.readAsDataURL(blob);
    } catch (error) { image.alt = "Image unavailable: " + error.message; }
  }
  async function download(id, format) {
    const messages = await th("Messages", {thread_id: id}, "Messages");
    const title = state(id).title || id;
    const rows = historyOf(id, messages);
    const lines = rows.map(row => ({name: row.type === "user" ? "You" : row.type === "assistant" ? "Assistant" : row.name || "Note",
      content: row.text ?? row.output ?? row.note ?? ""}));
    const html = format !== "md";
    const escape = str => String(str).replace(/[&<>"]/g, ch => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;"}[ch]));
    const content = html ? '<!doctype html><meta charset="utf-8"><title>' + escape(title) + '</title><h1>' + escape(title) + "</h1>"
      + lines.map(l => "<h2>" + escape(l.name) + "</h2><pre style='white-space:pre-wrap'>" + escape(l.content) + "</pre>").join("\n")
      : "# " + title + "\n\n" + lines.map(l => "## " + l.name + "\n\n" + l.content).join("\n\n");
    const url = URL.createObjectURL(new Blob([content], {type: html ? "text/html" : "text/markdown"}));
    const link = document.createElement("a");
    link.href = url; link.download = title.replace(/[\\/:*?"<>|]/g, "_") + (html ? ".html" : ".md");
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  addEventListener("dusk-disconnected", () => {
    active?.onerror?.();
    clearPrompt();
    for (const c of chats.values()) {
      c.approvals.clear(); c.questions = []; c.answers = [];
      c.live.busy = false;
      c.undo?.reject(new Error("Disconnected before Dusk confirmed the rewind."));
    }
  });
  addEventListener("dusk-reconnected", () => {
    // A second hello without 'resumed' makes Compact reopen the session, fetch
    // persisted messages, and subscribe again to the running turn and its approvals.
    if (active) active.emit({type: "hello", state: state(active.id)});
  });
  window.duskChat = {route, stream, picture, renderPicture, download, mask};
})();

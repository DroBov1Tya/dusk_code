import assert from "node:assert/strict";
import {readFile} from "node:fs/promises";
import test from "node:test";
import vm from "node:vm";

const script = await readFile(new URL("../web/dusk-chat.js", import.meta.url), "utf8");

function harness() {
  const calls = [], handlers = new Map(), storage = new Map();
  let onEvent, send;
  const status = {workspace_dir: "/workspace", model: "local/model", hide_keys: true};
  const row = {id: "chat", project: "/workspace", title: "Example", created_at: 1000};
  const messages = [{role: "User", message_id: "m0", sequence: 1, content: "First", created_at: 1000},
    {role: "Assistant", message_id: "m1", sequence: 2, content: "Reply", created_at: 1200,
      tool_calls: [{id: "call", name: "read", arguments: {path: "readme"}}]},
    {role: "Tool", message_id: "m2", sequence: 3, tool_call_id: "call", content: "contents", created_at: 1300}];
  const window = {dusk: {
    status: () => status, subscribe(handler) { onEvent = handler; },
    async request(call) {
      calls.push(call);
      if (call.Thread === "List") return {Threads: [row]};
      if (call.Project === "List") return {Projects: []};
      if (call.Project === "Archived") return {Archive: {chats: [], projects: []}};
      if (call.Thread?.Messages) return {Messages: messages};
      if (call.Thread?.Resume) return {Opened: {thread_id: "chat"}};
      if (call.Thread?.Send) return send ? send(call.Thread.Send) : "Done";
      if (call.Thread?.ArchiveEffect) return {ArchiveEffect: {turns: 0, teams: 0, jobs: 0}};
      if (call.Thread?.Seen || call.Thread?.Archive || call.Thread?.Unarchive) return "Done";
      throw Error("Unhandled request " + JSON.stringify(call));
    }
  }};
  vm.runInNewContext(script, {window, URL, URLSearchParams, location: {origin: "http://localhost"},
    queueMicrotask, document: {getElementById() {return null;}},
    addEventListener: (name, fn) => handlers.set(name, fn),
    localStorage: {getItem: k => storage.get(k), setItem: (k, v) => storage.set(k, v)}});
  return {api: window.duskChat, calls, status, handlers,
    event(event) { onEvent({Thread: {thread_id: "chat", event}}); },
    onSend(fn) { send = fn; }};
}

test("an idle send never interrupts the turn it is starting", async () => {
  const {api, calls} = harness();
  await api.route("/api/state");
  const data = await api.route("/api/sessions/chat");
  assert.equal(data.history[0].text, "First");
  assert.equal(data.history[1].text, "Reply");
  assert.equal(data.history[2].output, "contents");
  await api.route("/api/sessions/chat/message", {text: "Hello", mode: "steer"});
  assert.equal(calls.at(-1).Thread.Send.now, false);
});

test("queue acknowledgement may arrive after the message has already been admitted", async () => {
  const h = harness();
  await h.api.route("/api/sessions/chat");
  const events = [];
  const stream = h.api.stream("chat");
  stream.onmessage = m => events.push(JSON.parse(m.data));
  await Promise.resolve();
  h.event({TurnRunning: {started_at: 1200}});
  h.onSend(sent => {
    assert.equal(sent.now, false);
    h.event({UserMessage: {content: sent.text, created_at: 1400, sequence: 4, message_id: "m3"}});
    return "Done";
  });
  await h.api.route("/api/sessions/chat/message", {text: "Next", mode: "queue"});
  assert.equal(events.filter(e => e.type === "user").length, 1);
  assert.equal(events.at(-1).state.queued_messages.length, 0);
  h.handlers.get("dusk-reconnected")();
  assert.equal(events.at(-1).type, "hello");
  assert.equal(events.at(-1).resumed, undefined);
});

test("deleting from the sidebar is recoverable and uses the Dusk archive", async () => {
  const {api, calls} = harness();
  await api.route("/api/state");
  await api.route("/api/sessions/chat/delete", {});
  assert.equal(calls.at(-1).Thread.Archive.thread_id, "chat");
  await api.route("/api/workbench/restore", {id: "chat"});
  assert.equal(calls.at(-1).Thread.Unarchive.thread_id, "chat");
  assert.equal(calls.some(c => c.Thread?.Delete), false);
});

test("the chat's key display follows the core setting, including streamed fragments", () => {
  const {api, status} = harness();
  // Built from parts and repeated so secret scanners do not read it as a real key.
  const key = ["sk", "proj", "Fake1234".repeat(3)].join("-");
  assert.notEqual(api.mask(key), key);
  assert.match(api.mask("sk-test123", true), /•/);
  assert.equal(api.mask("read project/key-directory"), "read project/key-directory");
  status.hide_keys = false;
  assert.equal(api.mask(key), key);
});

test("overlapping tool calls retain their IDs through out-of-order results", async () => {
  const h = harness();
  await h.api.route("/api/sessions/chat");
  const events = [];
  const stream = h.api.stream("chat");
  stream.onmessage = m => events.push(JSON.parse(m.data));
  await Promise.resolve();
  for (const id of ["a", "b"])
    h.event({ToolStarted: {id, name: "read", arguments: {path: id}}});
  for (const id of ["b", "a"])
    h.event({ToolFinished: {call_id: id, result: {content: id + " result", is_error: false}}});
  assert.deepEqual(events.filter(e => e.type.startsWith("tool_")).map(e => [e.type, e.call_id]),
    [["tool_start", "a"], ["tool_start", "b"], ["tool_end", "b"], ["tool_end", "a"]]);
});

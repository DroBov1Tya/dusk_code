// node --test projects/clients/freehand/tests/workbench.test.cjs
const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const source = fs.readFileSync(require.resolve("../web/dusk-workbench.js"), "utf8");

function connect(request, native = false) {
  let deliver;
  const window = {
    duskNative: native,
    dusk: { request, status: () => ({ workspace_dir: "/workspace" }), subscribe(fn) { deliver = fn; } },
  };
  vm.runInNewContext(source, { window, URL, TextEncoder, TextDecoder, location: { href: "http://localhost/" } });
  return { route: window.duskWorkbench.route, emit: (event) => deliver(event) };
}

test("native terminal keeps UTF-8 bytes split across events before the open response", async () => {
  const input = [];
  const { route, emit } = connect(async (wire) => {
    if (wire.Thread === "List") return { Threads: [{ id: "chat", project: "/workspace" }] };
    if (wire.Terminal?.Open) {
      const bytes = new TextEncoder().encode("λ");
      emit({ Terminal: { id: "terminal", data: [bytes[0]] } });
      emit({ Terminal: { id: "terminal", data: [bytes[1]] } });
      return { Text: "terminal" };
    }
    if (wire.Terminal?.Input) { input.push(...wire.Terminal.Input.data); return "Done"; }
    throw Error("Unexpected request");
  }, true);
  const path = "/api/workbench/terminal";
  const t = await route(path, { action: "start", session: "chat" });
  assert.equal(t.output, "λ");
  await route(path, { action: "input", session: "chat", id: t.id, text: "λ" });
  assert.equal(new TextDecoder().decode(Uint8Array.from(input)), "λ");
  const polled = await route("/api/workbench/terminals?session=chat&id=terminal&after=1");
  assert.equal(polled.items[0].output, "");
  await assert.rejects(route(path, { action: "input", session: "different", id: t.id, text: "x" }), /closed/);
});

test("browser cannot open the desktop PTY", async () => {
  const { route } = connect(() => { throw Error("unexpected request"); });
  await assert.rejects(route("/api/workbench/terminal", { action: "start", session: "chat" }), /desktop/);
});

test("selects a thread's worktree exactly and does not read its parent project instead", async () => {
  const { route } = connect(async (wire) => {
    if (wire.Thread === "List") return { Threads: [{ id: "chat", project: "/project", branch: { dir: "/tree" } }] };
    if (wire.Project === "List") return { Projects: [{ id: "parent", dir: "/project" }] };
    throw Error("unexpected request");
  });
  await assert.rejects(route("/api/workbench/git?session=chat"), /saved Dusk project/);
});

test("quoted delimiters, line breaks and the last empty cell survive a table preview", async () => {
  const text = '\ufeffname,value\r\n"first, ""second""","a\nb"\r\nlast,';
  const { route } = connect(async (wire) => {
    assert.equal(wire.Project.ReadFile.path, "/workspace/test.csv");
    return { File: { text, stamp: { bytes: Buffer.byteLength(text) } } };
  });
  const result = await route("/api/sessions/chat/file-preview?path=/workspace/test.csv");
  assert.equal(JSON.stringify(result.rows), JSON.stringify([["name", "value"], ['first, "second"', "a\nb"], ["last", ""]]));
  assert.equal(result.cut, false);
});

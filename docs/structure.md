# How the code is laid out

The workspace is one core and thin clients over one protocol. This file says where a crate
goes and how one is built inside, so a new file has an obvious home.

## Workspace

```text
projects/
  protocol/          the vocabulary of the system; depends on nothing
  core/              the engine: all logic and state
  server/            the way into the core from outside its process: browsers today,
                     paired devices later
  clients/           what a person sees; they draw and ask, nothing else
    terminal/        `duskcode`
    desktop/         `duskcode-gui`
    browser/         the web page, built to wasm and embedded by the server
  evals/             tasks that measure the engine, and their runner
```

Dependencies point one way, down this tree: `clients -> server -> core -> protocol`. A
crate never reaches up it. A new client goes under `clients/`, a new program a plugin
ships under `plugins/`; nothing new goes at the root of `projects/`.

## Rules

1. **A module is a place with a front door.** A directory module has a `mod.rs` that says in
   its doc what the module is for, declares its submodules and re-exports the items others
   use, flat. Callers write `dusk_protocol::thread::Message`, never the path of the file it
   lives in. The files behind the door are free to move.
2. **One reason to change per file.** When a file grows a second reason to change, it
   becomes a directory with a file for each. A file past about 400 lines is a question; past
   800 it is an answer. `impl` blocks of one type may be spread over files, one per area
   (see `core/src/runtime/api`).
3. **Domains over layers.** Group by what a thing is about (`thread`, `config`, `project`),
   not by what it is (`types`, `utils`, `helpers`). A grab bag is a missing domain.
4. **Top level is a map.** The root of a crate holds its modules and the few files that
   start it (`lib.rs`, `main.rs`, `app.rs`). A feature does not add a file at the root: it
   goes into the module it belongs to, or becomes a module with a reason to exist.
5. **The protocol is a framework.** Its domains are the vocabulary of the whole system; the
   core and every client use the same words. A new request goes into `client/request/`
   under the area it belongs to, a new event field into the domain it is about.
6. **Clients draw, the core decides.** The clients keep presentation only; anything that
   decides, stores or checks lives in the core and reaches them through the protocol.
7. **Moves are mechanical and checked.** A restructure changes paths and nothing else: no
   behavior, no renames of types, one commit that builds and passes tests.

## Map

Regenerate with `scripts/structure-map.sh` in the commit that changes the tree.

### protocol

```
agent/  (2)
catalog/  (6)
client/  (22)
  command/  (2)
  hello/  (3)
  request/  (10)
config/  (17)
model/  (8)
plugin/  (15)
  contract/  (4)
project/  (16)
  graph/  (5)
release/  (5)
system/  (3)
text/  (7)
  keys/  (3)
theme/  (6)
  catalog/  (4)
thread/  (69)
  block/  (18)
    diagram/  (12)
  message/  (6)
  team/  (7)
  team_layout/  (5)
  transcript/  (17)
    log/  (8)
tools/  (8)
```


### core

```
backup/  (15)
  archive/  (13)
    lock/  (4)
    restoring/  (4)
catalog/  (13)
  history/  (4)
  nodes/  (5)
  prompts/  (3)
client/  (47)
  handle/  (9)
  scope/  (5)
  serve/  (30)
    access/  (4)
    chat/  (7)
    project/  (5)
    setup/  (4)
    tests/  (4)
    window/  (3)
config/  (16)
  file/  (7)
  section/  (7)
init/  (6)
  logs/  (2)
mcp/  (4)
message/  (22)
  commands/  (12)
    client/  (5)
    thread/  (5)
  sources/  (7)
net/  (3)
platform/  (12)
  linux/  (4)
  macos/  (2)
plugins/  (70)
  broker/  (5)
  contract/  (6)
  installed/  (4)
  platform/  (5)
  process/  (3)
  store/  (38)
    connector/  (4)
    download/  (5)
    inspect/  (3)
    lists/  (5)
    provenance/  (3)
    skills/  (3)
    tests/  (13)
  ui/  (7)
    phone/  (2)
project/  (45)
  episodes/  (4)
    tests/  (2)
  folder/  (5)
  forge/  (11)
    pull/  (3)
    tracking/  (4)
  git/  (11)
    branch/  (3)
    call/  (3)
  graph/  (6)
  ledger/  (4)
providers/  (37)
  anthropic/  (4)
  google/  (5)
  openai/  (6)
  output/  (3)
  transport/  (4)
  usage/  (6)
release/  (13)
  files/  (4)
  updates/  (7)
runtime/  (166)
  agent/  (49)
    agent/  (20)
    repeats/  (17)
    skill_nudge/  (3)
  api/  (21)
    plugins/  (1)
  goal/  (5)
  jobs/  (3)
  team/  (35)
    tests/  (13)
  thread/  (47)
    context/  (2)
    runner/  (36)
secrets/  (6)
state/  (87)
  agents/  (5)
  archive/  (1)
  db/  (4)
  project/  (11)
    graph/  (6)
  thread/  (61)
    conversation/  (11)
    goal/  (3)
    work/  (36)
terminal/  (5)
tools/  (104)
  agents/  (4)
  computer/  (21)
    backend/  (5)
    overlay/  (3)
  console/  (20)
    rerun/  (5)
    shape/  (7)
    terminal/  (1)
  files/  (18)
    graph/  (7)
  git/  (5)
  harness/  (28)
    propose_session/  (1)
    tasks/  (7)
    workshop/  (4)
voice/  (15)
  local/  (7)
```


### clients/desktop

```
columns/  (35)
  inspector/  (18)
    overview/  (3)
  sidebar/  (6)
  terminal/  (4)
  topbar/  (3)
dev/  (15)
  graph/  (2)
modal/  (15)
pages/  (166)
  archive/  (2)
  artifacts/  (3)
  chat/  (74)
    activity/  (4)
    audio/  (4)
    composer/  (7)
    dictation/  (3)
    dock/  (4)
    messages/  (24)
    model_menu/  (4)
  customize/  (25)
    plugins/  (19)
  file/  (2)
  graph/  (5)
  review/  (4)
  schedules/  (3)
  settings/  (31)
    ai/  (6)
    providers/  (7)
  team/  (8)
  welcome/  (7)
platform/  (4)
plugins/  (10)
ui/  (17)
  theme/  (2)
workspace/  (7)
```


### server

```
auth/  (4)
files/  (4)
local/  (9)
  version/  (1)
```

The library the terminal and desktop clients link to serve browsers; it has no binary of its own and the
built bundle is embedded in each of them. `auth` (token, sessions, limit), `files` (`assets`:
the bundle embedded from `clients/browser/dist`; `cards`, `outputs`: pictures and sounds), `guard`
(host, origin, security headers), `bridge` (one WebSocket per browser), `server` (routes,
start, stop). Everything else is the core's.

### clients/browser

```
api/  (10)
auth/  (2)
chat/  (36)
  data/  (2)
  inspector/  (9)
  shown/  (5)
columns/  (4)
dev/  (3)
  graph/  (2)
pages/  (49)
  customize/  (16)
    workshop/  (8)
  graph/  (7)
  settings/  (16)
  welcome/  (4)
ui/  (8)
```


The Leptos client, built to wasm with trunk. `link` is the WebSocket, `api` the typed calls by domain,
`state` what the whole page knows, `chat/data` the transcript as plain data (testable without a
browser), `markdown` model output as DOM text only, `dev` made-up chats in debug builds only. It draws and
calls; it decides nothing.

### clients/terminal

```
app/  (70)
  composer/  (7)
  keys/  (15)
  panels/  (26)
    settings/  (10)
  tabs/  (1)
  thread/  (12)
    transcript/  (3)
cli/  (8)
host/  (4)
screensaver/  (12)
  scenes/  (6)
session/  (29)
  actions/  (17)
ui/  (85)
  sidebar/  (7)
  text/  (7)
  thread/  (23)
    input/  (9)
    transcript/  (10)
  windows/  (42)
    panels/  (34)
    settings/  (6)
```


A number is the count of Rust files in a directory. `evals` is small and keeps its own layout.

When a file grows past what one reason to change holds, split it the way the existing ones were: a type's `impl` blocks by area into files of a directory module that keeps the type's path (`runtime/api`, `config/file`, `runtime/agent/agent`), tests into a `tests` file or directory beside the code.

### evals

Flat: `args`, `overrides`, `task`, `sandbox`, `score` beside `main.rs`, and `run/`: the runner,
the core it starts on a runtime of its own so a run can kill it (`core`), and where it kills
(`kill`). The tasks are in `projects/evals/tasks/`.

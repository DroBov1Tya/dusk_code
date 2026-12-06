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
config/  (22)
  extension/  (3)
  provider/  (4)
  settings/  (4)
  voice/  (3)
model/  (11)
  provider/  (3)
  spend/  (3)
  stream/  (3)
plugin/  (18)
  contract/  (4)
  interface/  (5)
  workshop/  (6)
project/  (18)
  changes/  (4)
  graph/  (5)
    shown/  (2)
  repo/  (3)
release/  (5)
system/  (4)
text/  (7)
  keys/  (3)
theme/  (6)
  catalog/  (4)
thread/  (73)
  block/  (18)
    diagram/  (12)
  context/  (3)
  message/  (6)
  offer/  (3)
  plan/  (3)
  run/  (4)
  team/  (7)
  team_layout/  (5)
  transcript/  (17)
    log/  (8)
tools/  (11)
  call/  (3)
  question/  (3)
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
platform/  (15)
  linux/  (4)
  macos/  (2)
  permissions/  (3)
plugins/  (74)
  broker/  (5)
  contract/  (6)
  installed/  (4)
  interface/  (2)
  platform/  (5)
  process/  (3)
  store/  (39)
    connector/  (4)
    download/  (5)
    inspect/  (3)
    lists/  (5)
    provenance/  (3)
    skills/  (3)
    tests/  (14)
  ui/  (7)
    phone/  (2)
project/  (46)
  episodes/  (4)
    tests/  (2)
  folder/  (5)
  forge/  (11)
    pull/  (3)
    tracking/  (4)
  git/  (12)
    branch/  (3)
    call/  (3)
  graph/  (6)
  ledger/  (4)
providers/  (40)
  account/  (9)
    usage/  (6)
  anthropic/  (4)
  google/  (5)
  openai/  (7)
    chatgpt/  (3)
  output/  (3)
  transport/  (4)
release/  (13)
  files/  (4)
  updates/  (7)
runtime/  (182)
  agent/  (55)
    agent/  (23)
    messages/  (4)
    model_call/  (5)
    repeats/  (18)
    skill_nudge/  (3)
  api/  (24)
    catalog/  (4)
    plugins/  (1)
    provider/  (4)
    thread/  (6)
  goal/  (5)
  jobs/  (3)
  model/  (3)
  team/  (39)
    branches/  (5)
    checks/  (6)
    members/  (7)
    messages/  (4)
    tests/  (13)
  thread/  (49)
    context/  (2)
    runner/  (37)
    tests/  (3)
secrets/  (6)
state/  (92)
  agents/  (5)
  archive/  (2)
  db/  (4)
  project/  (11)
    episodes/  (2)
    graph/  (6)
  thread/  (66)
    conversation/  (13)
    git/  (3)
    goal/  (3)
    ledger/  (3)
    settings/  (4)
    work/  (36)
terminal/  (5)
tools/  (111)
  agents/  (4)
  computer/  (23)
    actions/  (8)
    backend/  (5)
    overlay/  (3)
    screen/  (2)
  console/  (21)
    rerun/  (5)
    run/  (5)
    shape/  (7)
    terminal/  (2)
  files/  (18)
    change/  (4)
    changes/  (2)
    graph/  (7)
  git/  (5)
    tests/  (2)
  harness/  (32)
    display/  (5)
    history/  (3)
    memory/  (4)
    tasks/  (7)
    user/  (5)
    workshop/  (5)
voice/  (15)
  local/  (7)
```

### clients/desktop

```
columns/  (36)
  inspector/  (18)
    git/  (4)
    overview/  (3)
    plan/  (2)
  sidebar/  (6)
  terminal/  (4)
  topbar/  (3)
dev/  (16)
  chat/  (7)
  graph/  (2)
  team/  (2)
interface/  (6)
modal/  (17)
  arbiter/  (2)
  subagents/  (5)
  viewers/  (4)
pages/  (182)
  archive/  (2)
  artifacts/  (3)
  chat/  (82)
    activity/  (4)
    audio/  (4)
    bar/  (10)
    composer/  (8)
    dictation/  (3)
    dock/  (4)
    markdown/  (7)
    messages/  (28)
    navigation/  (4)
    waiting/  (4)
  customize/  (26)
    plugins/  (20)
  file/  (2)
  graph/  (5)
  review/  (4)
  schedules/  (3)
  settings/  (36)
    ai/  (6)
    behavior/  (8)
    permissions/  (3)
    program/  (3)
    providers/  (7)
    search/  (3)
  team/  (9)
    layers/  (4)
  welcome/  (8)
platform/  (6)
plugins/  (11)
  view/  (4)
ui/  (17)
  motion/  (4)
  theme/  (2)
  widgets/  (6)
workspace/  (7)
```


### server

```
auth/  (4)
files/  (4)
interface/  (6)
local/  (9)
  version/  (2)
```

The library the terminal and desktop clients link to serve browsers; it has no binary that is shipped and the
built bundle is embedded in each of them. `auth` (token, sessions, limit), `files` (`assets`:
the bundle embedded from `clients/browser/dist`; `cards`, `outputs`: pictures and sounds), `guard`
(host, origin, security headers), `bridge` (one WebSocket per browser), `server` (routes,
start, stop), `interface` (a plugin's desktop interface: `program` starts it confined,
`hello` lets it in, `pipe` carries its frames over stdin and stdout, `host` answers its
host lines). Everything else is the core's. Its one binary, `hello-interface`
(`tests/fixtures/hello-interface`), is the example interface plugin the tests run; it is
not shipped.

### clients/browser

```
api/  (10)
auth/  (2)
chat/  (41)
  composer/  (6)
  data/  (2)
  inspector/  (9)
  shown/  (5)
  strips/  (5)
  text/  (4)
  transcript/  (6)
columns/  (4)
dev/  (3)
  graph/  (2)
pages/  (53)
  customize/  (16)
    workshop/  (8)
  graph/  (7)
  settings/  (20)
    agent/  (4)
    app/  (5)
    safety/  (4)
    workspace/  (4)
  welcome/  (4)
ui/  (8)
```


The Leptos client, built to wasm with trunk. `link` is the WebSocket, `api` the typed calls by domain,
`state` what the whole page knows, `chat/data` the transcript as plain data (testable without a
browser), `markdown` model output as DOM text only, `dev` made-up chats in debug builds only. It draws and
calls; it decides nothing.

### clients/terminal

```
app/  (73)
  composer/  (7)
  keys/  (16)
    chats/  (4)
    folders/  (6)
  panels/  (28)
    agents/  (2)
    chats/  (4)
    folders/  (6)
    settings/  (10)
    workshop/  (2)
  tabs/  (2)
  thread/  (12)
    transcript/  (6)
cli/  (8)
host/  (4)
screensaver/  (12)
  scenes/  (6)
session/  (30)
  actions/  (18)
    chats/  (2)
    folders/  (5)
    settings/  (2)
    store/  (2)
  tabs/  (2)
  thread/  (2)
ui/  (87)
  sidebar/  (7)
  text/  (7)
  thread/  (23)
    input/  (9)
    transcript/  (10)
  windows/  (44)
    panels/  (36)
    settings/  (6)
```


A number is the count of Rust files in a directory. `evals` is small and keeps its own layout.

When a file grows past what one reason to change holds, split it the way the existing ones were: a type's `impl` blocks by area into files of a directory module that keeps the type's path (`runtime/api`, `config/file`, `runtime/agent/agent`), tests into a `tests` file or directory beside the code.

### evals

Flat: `args`, `overrides`, `task`, `sandbox`, `score` beside `main.rs`, and `run/`: the runner,
the core it starts on a runtime of its own so a run can kill it (`core`), and where it kills
(`kill`). The tasks are in `projects/evals/tasks/`.

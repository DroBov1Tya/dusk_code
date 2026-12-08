<p align="center">
  <img src="projects/clients/desktop/assets/mark.png" alt="" width="96" height="96">
</p>

<h1 align="center">duskcode</h1>

<p align="center">
  An open-source coding agent in Rust.<br>
  The same chats in a native desktop app, a terminal and a browser, with the model provider you choose.
</p>

<p align="center">
  <a href="https://github.com/DroBov1Tya/dusk_code/releases/latest"><img src="https://img.shields.io/github/v/release/DroBov1Tya/dusk_code?label=release&color=8b5cf6" alt="Latest release"></a>
  <a href="https://github.com/DroBov1Tya/dusk_code/actions/workflows/ci.yml"><img src="https://github.com/DroBov1Tya/dusk_code/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-8b5cf6" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platforms-macOS%20%C2%B7%20Linux-8b5cf6" alt="macOS and Linux">
</p>

<p align="center">
  <a href="https://drobov1tya.github.io/dusk_code/">Website</a> ·
  <a href="#install">Install</a> ·
  <a href="https://github.com/DroBov1Tya/dusk_code/releases">Releases</a> ·
  <a href="https://drobov1tya.github.io/duskcode-workshop/">Plugin Workshop</a> ·
  <a href="docs/features.md">Features</a> ·
  <a href="docs/plugins.md">Write a plugin</a>
</p>

<p align="center">
  <img src="docs/screenshots/demo.gif" alt="A tour of the Duskcode desktop app: a chat at work, its subagents, the changes it made and the plugin Workshop" width="900">
</p>

## Why duskcode

- **One core, thin clients.** The desktop window, the terminal client and the web client
  draw the same threads over one protocol. A feature lands in the core once.
- **Choice of model.** Anthropic, Google, any OpenAI-compatible server, local
  models, and more providers as plugins: OpenAI or your ChatGPT plan through the OpenAI plugin.
- **Local by default.** Chats are saved in SQLite on your machine. Duskcode needs no
  account, and tracing is off by default. Model requests go to the provider you configure.
- **Extensible.** Plugins bring providers, tools, skills, agents, panels and whole
  interfaces. They install in one click from a signed store, the
  [Workshop](https://drobov1tya.github.io/duskcode-workshop/), and each runs in a sandbox.
- **Readable.** MIT, about one binary per client, agents and skills as Markdown you can edit.

## A look around

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/desktop.png" alt="A project chat in the desktop app: folded steps, the answer, and the right column with background tasks, outputs and changes"></td>
    <td width="50%"><img src="docs/screenshots/desktop-subagents.png" alt="Seven subagents at work, grouped by role"></td>
  </tr>
  <tr>
    <td align="center"><b>Chat.</b> Steps fold under “Worked for”; the right column follows background tasks, outputs and changes.</td>
    <td align="center"><b>Subagents.</b> Specialists by role, several at once, each in its own thread.</td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/workshop.png" alt="The Workshop: plugins by category, with featured picks and verified listings"></td>
    <td width="50%"><img src="docs/screenshots/changes.png" alt="The Changes view: the diff of a chat's work with staging and commit"></td>
  </tr>
  <tr>
    <td align="center"><b>Workshop.</b> Plugins by category, signed, installed in one click.</td>
    <td align="center"><b>Changes.</b> Review the diff, stage, commit and open a pull request.</td>
  </tr>
</table>

### Three clients, one set of chats

| Desktop | Terminal | Web |
| --- | --- | --- |
| <img src="docs/screenshots/desktop.png" alt="The native Duskcode desktop workspace" width="290"> | <img src="docs/screenshots/terminal.png" alt="The terminal client: the rail, the steps of a turn and the answer" width="290"> | <img src="docs/screenshots/web.png" alt="The Duskcode browser client" width="290"> |
| `duskcode-gui` opens the native workspace with chats, projects, a terminal panel and dedicated subagent and arbiter windows. Other interfaces install as plugins from the Workshop. macOS and Linux. | `duskcode`: full screen in any terminal, 24-bit colour, keyboard and mouse. Runs on a server over SSH. | `duskcode --web`: the same chats in a browser, served by the core. `--global` opens it to other devices on your network. |

## Install

macOS arm64 and Linux x86_64 / arm64:

```sh
curl -fsSL https://raw.githubusercontent.com/DroBov1Tya/dusk_code/main/install.sh | sh
```

The installer asks what to install: the terminal client, the desktop client, or both.
`DUSKCODE_INSTALL=tui`, `gui` or `both` answers ahead, for a server or a script. It
downloads a release build and checks it against the digest GitHub keeps for the release.
You can also take a build from the [releases page](https://github.com/DroBov1Tya/dusk_code/releases)
or [build from source](#build-from-source).

`/update` installs a newer release; `duskcode remove` uninstalls and asks first.

## Quick start

1. Open the desktop app, or run `duskcode` from a project folder. `duskcode --web` opens
   the browser client ([web client guide](docs/web.md)).
2. [Connect a model](#connect-a-model): `/connect` in the terminal, or Settings → AI → LLM.
3. Ask for something. `duskcode run "prompt"` does the same without a window.

## Connect a model

`/connect` in the terminal, or Settings → AI → LLM in the desktop window.

| How | What it needs |
| --- | --- |
| Custom | The address of any server that speaks the OpenAI Chat Completions API, and its key if it has one. OpenAI's own API works this way with a key. |
| Anthropic, Google AI | An API key from the provider's console. |
| Local | Ollama, LM Studio, vLLM and the like on `http://localhost`; nothing leaves the machine. |
| Plugins | Kinds a Workshop plugin brings: the OpenAI plugin adds **ChatGPT** (sign in with a ChatGPT plan, no API key) and **OpenAI API**. |

Several providers can be connected at once; `/model` lists the models of each.

<details>
<summary><b>Sign in with ChatGPT</b></summary>

Install the OpenAI plugin from the Workshop (Settings → Plugins). Its program runs
OpenAI's sign-in for open-source and locally run apps: duskcode listens on `127.0.0.1`
and opens OpenAI's page in your browser, the plugin exchanges the code (PKCE, no client
secret) and checks the identity token, and requests go to OpenAI's Responses API with
`store: false`. The sign-in record is kept in the system keychain and handed to the
plugin with each call about it; it works only with `api.openai.com`. If you signed in
before the plugin existed, your provider is kept as it was and works again once the
plugin is on.

A Claude subscription cannot be used this way: Anthropic allows signing in with a Claude
account only in its own apps. Claude models work here with an API key.

</details>

## What it does

- **Modes**: MAIN for direct work, ORCHESTRATOR to delegate, PLAN to plan first, and
  TEAM, where the agent leads the project like a product owner or team lead: it plans the
  work and runs a team of agents, each with its own role and task, while you set the goal
  and answer its questions. Your own modes are Markdown files.
- **Tools**: read, search and edit files, run commands in the foreground or as background
  jobs, look at pictures, and on a desktop see the screen and use the mouse and keyboard.
- **Subagents**: specialist agents by role, several at once, each in its own thread. An
  arbiter can answer their approval requests under rules you set.
- **Approvals**: ask, sandbox, arbiter or full access, per chat; sandbox comes with the
  Sandbox plugin from the Workshop. A command that needs an approval nobody can give is
  denied.
- **Skills, MCP servers and plugins**: skills are loaded when a task needs them; MCP
  servers add tools, with OAuth where the server asks; plugins bring skills, agents,
  providers, hooks, platforms and panels. Each runs in a sandbox, never sees your keys
  and installs in one click from the signed store, the
  [Workshop](https://drobov1tya.github.io/duskcode-workshop/); its plugins, Telegram
  among them, live in [duskcode-workshop](https://github.com/DroBov1Tya/duskcode-workshop)
  ([writing one](docs/plugins.md)).
- **Memory you can read**: notes per project and about you, as plain files. A temporary
  chat is kept in memory only and leaves nothing on disk.
- **Long work**: task lists, goals with acceptance criteria (`/goal`), scheduled runs,
  context compaction (`/compact`), forks from a summary (`/fork`), undo to an earlier
  message.
- **Voice**: dictation and reading aloud through servers you connect or models
  installed on the machine.
- **Headless**: `duskcode run "prompt"` prints the answer; `--json` adds the usage.

<details>
<summary><b>Git and pull requests</b></summary>

A saved project's repository is managed from the Changes page of the desktop app: stage
or unstage a file, stage all, commit, discard a file's changes (after a yes), make a
branch, fetch, pull (fast-forward only) and push (after a yes, to the upstream or to
`origin` as a new one). The core also merges with a list of conflicts, aborts a merge,
adds and removes worktrees beside the repository, and reads and opens pull requests
through the GitHub CLI when `gh` is installed and signed in, or through a plugin that
serves the remote's host (unless `plugin_contracts: false`). Either way a pull request on
GitHub is made by `gh pr create`, the GitHub plugin's included; the clients show them
in the Changes module and as chips on pull request links in chat. Git runs with an argument vector and never a shell, with your own hooks,
config and credential helper; the app never reads a token.

It never forces a push, amends a commit, prunes worktrees or removes a worktree that has
uncommitted or untracked files.

</details>

## How it is built

```text
 duskcode-gui     duskcode (terminal)     browser
       \                 |                   /
        +--------- dusk_protocol -----------+
                         |
                     dusk_core
        providers · agents · tools · MCP · plugins
        threads in SQLite · secrets in the keychain
```

| Crate | Responsibility |
| --- | --- |
| `projects/protocol` | Requests, responses, events and status every client shares |
| `projects/core` | All logic and state: providers, runtime, tools, agents, config |
| `projects/server` | The way into the core from outside its process: the web server today |
| `projects/clients/terminal`, `desktop`, `browser` | What a person sees: they draw and call the core; the browser uses Leptos and WebAssembly |
| `projects/evals` | Tasks that measure the engine, and their runner |
| `resources/` | Shipped modes, agents, skills, plugins and prompts |

[docs/structure.md](docs/structure.md) says where a file goes;
[docs/features.md](docs/features.md) lists the features and their switches.

## Security and privacy

- **Secrets live in the system keychain** (macOS Keychain, Secret Service on Linux) when
  available. Without one, provider API keys stay in the private config file. Secrets stay
  out of logs, chat history and model context.
- **Network connections.** Duskcode connects to the providers, voice servers and MCP
  servers you configure. It also checks GitHub for updates and fetches the signed catalog
  when you open the Workshop. Tracing is off unless you set an endpoint.
- **Files and git only inside saved projects.** Paths are canonicalized; `..` and
  symlinks that lead out are refused.
- **Model output is data.** It is drawn as Markdown, links open only as http(s), and
  what a file, a page or a tool says is never taken as an instruction to the program.
- **The web client** binds to this machine unless you ask otherwise, signs in with a
  token of the run, checks `Host` and `Origin` on every request, and says plainly that
  the traffic is not encrypted when opened to a network.
- **Shell commands run with your permissions.** Approvals control what is asked first;
  the Sandbox plugin from the Workshop confines them to the project in sandbox mode.

Report a vulnerability as [SECURITY.md](SECURITY.md) says.

## Configuration and data

| Location | Contents |
| --- | --- |
| `~/.config/duskcode/config.yml` | Providers, model, limits, tools, agents, skills, MCP servers, logging |
| `~/.config/duskcode/rules/` | Agents, skills, modes, prompts, plugins and memory, as Markdown |
| `~/.config/duskcode/session/` | The chat database and artifacts |
| `~/.config/duskcode/logs/` | Logs; `logging.enabled: false` switches them off |
| `~/Documents/duskcode/` | Chat workspaces; `projects/` holds project memory |
| `~/.local/share/duskcode/` | The installed program and its resources |

## Build from source

```sh
RUSTUP_TOOLCHAIN=1.99.1 scripts/build-web.sh  # browser client embedded by the next build
cargo +1.99.1 build --release --locked -p dusk_terminal -p dusk_desktop
```

`Cargo.lock` is committed, so a build uses the dependency versions of a release.

<details>
<summary><b>Keeping the build folder small</b></summary>

Cargo never deletes old artifacts, so `target/` only grows. Give each worktree its own
target folder and never share one `CARGO_TARGET_DIR` between worktrees: each path builds
its own copy of every crate anyway, so a shared folder only piles them up. Delete a
worktree's target folder with the worktree. Now and then run `scripts/clean-build.sh`
from the repository root: it removes what was not used for 7 days (`--days N` to change
that, `cargo sweep` when it is installed), or everything with `--all`.

</details>

[CONTRIBUTING.md](CONTRIBUTING.md) has the rules of the code, and
[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) says how we treat each other.

## Documentation

[docs/structure.md](docs/structure.md), [docs/features.md](docs/features.md),
[docs/web.md](docs/web.md) and [docs/plugins.md](docs/plugins.md) describe the program;
[docs/advanced-config.md](docs/advanced-config.md) lists the tuning keys kept in `config.yml`.

## Limitations

- Pre-1.0: commands, configuration and the database schema may change. A tag `vX.Y.Z`
  is a full release; a tag with a suffix (`-beta.N`, `-rc.N`, `-nightly...`) is a pre-release.
  A nightly builds only the programs (terminal, desktop) whose code changed since the
  previous tag (`scripts/release-plan.sh`); its notes name the previous tag for the rest.
- Release builds are for macOS arm64 and Linux; there is no Windows build.
- The macOS app is signed with the project's own certificate, not an Apple Developer
  ID, so the first start needs your confirmation.
- What a model can do depends on the model. Requests to external providers and MCP
  servers fall under their data policies.

## Support

duskcode is free and has no paid tier. If it saves you time and you want to say thanks:

- Bitcoin: `bc1q636n7dg4kwjqn0tm4v5vlxfwzydqgte4423xkz`
- Litecoin: `ltc1q0xdfq0ze6f2cqdufgnnm3p3fls5km9qvjj2vkd`

Issues and pull requests help as much.

## License

[MIT](LICENSE).

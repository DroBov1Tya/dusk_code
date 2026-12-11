# Changelog

What changed in each release. A release's section here is also its notes on GitHub.
Nightly versions are pre-releases tagged on main; full releases are tagged on `release/X.Y`
branches after end-to-end testing. Entries of unreleased changes live in `changes/`.

## Unreleased

## 0.80.1 - 2026-12-11

### Added

- A chat's background work in one list: the desktop app's right column has a Background tasks module (the Jobs module before) and the browser client a Background tab with the chat's background commands and its subagents and team members, each with its kind, name, a live clock and a Stop button. A command unfolds to its command and output, an agent opens its chat. Under them a quiet line says how many finished and failed and unfolds to the finished ones with how each ended and how long it ran; the module's header says the same while it is folded. The terminal's Background section adds the same finished and failed line under the running jobs.

- What a chat handed over and changed, in the desktop app's right column and the browser client's side column. Outputs lists the files the chat and its agents created that are still there and the pictures it showed, newest first, by name and folder; a click opens one as a link to it would and a right click offers Open, Copy path, Show in Finder and Delete. Changes lists each branch the chat and its agents work on, its worktree's branch against the branch it was made from or the chat's own folder against its last commit, with the lines added and removed and the files, and the pull requests they opened or linked; the chat's folder opens the review of its changes. Each module's header sums it up, such as "+177 −50 · 2 pull requests". The repository module that was called Changes is now called Git. New `work.chat_outputs` and `work.chat_changes` requests (protocol 60).

- The message box now continues Markdown lists as you type, in the desktop, browser and terminal chats. Shift+Enter at the end of a numbered, bulleted or task item (`1. `, `- `, `- [ ] `) starts the next item with the same indentation, and an ordered item inserted in the middle renumbers the ones after it; on an empty item it ends the list instead. Backspace right after a marker removes the whole marker, and Tab and Shift+Tab on a list line move the item a level in or out. Nothing happens inside a code fence, and pasted text is left as it is.

- Hovering a web link in chat shows a small card with the site, an Open button, and the page's title and description as text, read by the core (public addresses only, no cookies, a few seconds and 256 KiB at most, kept for an hour); Settings, Appearance, "Show link previews on hover" turns it off. Hovering a link to a local file or folder shows its full path. Desktop and web apps.

- A plugin's manifest can give a `title`, shown on its tab in Settings, Plugins and in the `/plugins` list instead of its id, in the desktop, browser and terminal apps. Protocol 57.

- Plugins can observe usage for a team's own telemetry: with a `telemetry` hook and the `observe_events` permission a plugin gets batches of events (controls pressed by a stable id such as `composer.send`, sessions, turns with duration, tokens, cost and model, tool calls, errors by kind, approvals, installs, settings changed by key), never text, files or paths, and nothing is collected while no such plugin is on. A plugin's manifest can describe its settings (text, url, number, toggle, select and action buttons), which get a tab of their own under Settings, Plugins in the desktop and web apps and `e key=value` in the terminal's /plugins; `network: [{from_setting: collector_url}]` lets it reach the address the user types there. Protocol 56.

- The Workshop is one page in every client: search, kind tabs (All, Plugins, Interfaces, Connectors, Skills, Agents), filters and order (Most installed, Recently updated, New, Name; Verified only, Installed, Compatible only), and a rail of categories with counts. Its landing shows your installed items with their state and a menu (details, settings, update, turn on or off, remove), then Most used, New, Recently updated and one section per category, each opening whole; a listing's page shows its categories and more of its category. A category this version does not know is shown under Other instead of marking the item not compatible.

- Desktop: a chat opened again after a turn finished while it was not shown has a "New" line above that turn's final answer; the line goes when the chat is left.

- A plugin can ask to write in a folder outside its own, `write: [~/.pentacore]` beside `read`, shown as "write in ~/.pentacore" when it is switched on, and to run the program of an installed release connector, `exec: [connector:pentacore]`, shown as "run the pentacore connector's program". The Workshop's PentaCore plugin uses both to show what the memory holds and to clear it. An update that asks for either stays off until it is switched on again.

- A call to an MCP server's tool carries a small tag with the server's name in the chat's steps and on the live line, and shows the tool's own name (`remember`, not `pentacore__remember`); the browser shows the same tag, the terminal a dim `mcp:<server>` before the step.

- The terminal's Workshop opens with `/workshop` or F4, switches an installed plugin, connector, skill or agent on or off with Ctrl+E (shown as "off" on its row), takes clicks and the wheel, and Esc closes it unless it was opened from `/plugins`.

### Changed

- One Changes module in the desktop app's right column: it lists the files the chat changed in its folder, each with its added and removed lines, then the branches its agents work on and its pull requests, and its header sums the files and lines. A click on a file opens the full view of the changes on that file, and "View all changes" opens it as a whole, also when nothing changed. The separate Git module is gone: its branch, pull requests, branches to switch to and worktrees moved to the full view, beside the changed files, the diff and the commit box.

- Chat text in the desktop app now fades out behind the message box: the transcript runs on under the box and what stands with it, so nothing cuts it off at an edge of its own above the box's rounded corners.

- Chat text in the desktop app reads down to just above the message box: the fade at the transcript's foot is a few pixels high, and the room kept for the panel tab no longer pushes it up.

- Rounded corners are drawn a little larger, about a fifth above the nominal 6, 8, 12 and 16 px, so the circular corners of the desktop app and of the browser client read as close as a circle can to the continuous corners of the design; where the browser draws real continuous corners it keeps the nominal sizes. Cards, menus, windows, rows, buttons, fields, chips, message boxes, code blocks and pictures all follow the one scale.

- Rounded corners follow one scale (6, 8, 12 and 16 px) in the desktop app and the browser, and a shape inside another keeps its corners concentric with it. Browsers that draw continuous corners give the message box, windows, cards and buttons smooth squircle corners.

- The drag edges of the sidebar, the right column, the terminal and the bottom plugin dock now light and take the resize cursor only after the pointer has rested on them for 0.4 s, so sweeping across the window no longer flashes them or starts a resize by a stray press. They fade in over 120 ms, and a drag in progress keeps the edge lit wherever the pointer goes.

- Pictures the agent showed with the picture tool are also attached under the turn's final answer, in order and each once, so the folded steps hide none of them; Save As and Copy Image work there too. In the desktop and web apps.

- In desktop chat, a link lights softly under the pointer and goes out the same way, over about 140 ms, instead of switching at once; web links and links to files and folders alike.

- NanoGPT's balance and subscription windows moved out of the core into the Workshop plugin `nanogpt`. A provider plugin can now read a provider's account for a key kind (`account: true`, the `account` call): its balance and usage windows, with what was used of how much, show where a provider's balance and limits always did. The provider's key is lent to the plugin's broker for that call and put into its requests to the provider's own origin only; the plugin never sees it. A NanoGPT provider already saved keeps its key, models and settings and keeps working as an OpenAI-compatible one; a one-time note points to the plugin, and once it is installed the saved provider's balance and limits come back without connecting again.

- Every button, row, tab and fold answers a press with a short animation: in the desktop app it dents on the frame it is pressed, stands long enough to be seen however quick the click and lets go over 140 ms; in the browser it sinks a little and dims, and eases back on release. Both follow the system's reduced-motion setting.

- Every request carries fewer tokens: the system prompts no longer repeat what the tools' own descriptions say about them (about 500 fewer per request in a chat and 550 in an agent), and rules that belonged to one tool, such as how to keep the project graph current or what a brief to an agent holds, now travel with that tool, so a mode or a setting without the tool no longer mentions it. No change in behaviour is intended.

- The README opens with a tour of the desktop app and fresh screenshots of the chat, subagents, the Workshop and Changes; the install command moved into its own Install section below them.

- More of the interface moves in instead of appearing: in the desktop app the error banner and the To the newest message button fade in and out, the plan and goal strips, queued messages and a thought's or goal's unfolded text slide in, and the message box's menus fade in; in the browser the shade under a window, sheets, strips, an approval, a tab's page and the side columns come in with a short fade or slide.

- Right arrow now takes in the suggested next message like Tab does, in the desktop, browser and terminal chats: over an empty message box with a suggestion showing it fills the box in; anywhere else it moves the caret as before. The hint beside the suggestion reads "Tab / →".

- Text scrolled up out of a chat now dissolves into the page under the top instead of being cut at a hard line, in the desktop app (chat and subagent chat) and in the browser client; the fade is there only while something is scrolled above.

- When a turn ends on its answer, what it did and said on the way folds into the "Worked for" line in a short motion instead of in one frame: its height runs down to the line as it fades, the line comes in at the end, and at the end of the chat the answer stays where it is while what is above slides down. A reader scrolled up into that history keeps it open until they go back to the end of the chat or scroll it out of sight; out of sight it folds at once with nothing on screen moving. Opening and folding the line by hand uses the same motion, a very tall history fades and is then set instead of running, and with reduced motion it folds at once. Desktop app and browser client.

- A finished turn folds the way to its final answer (steps, thinking and the words said on the way) into one "Worked for …" line at the left above the answer, with its tokens and cost; a click unfolds the whole history in order. A turn under way shows everything as before, and one that ends without an answer keeps its steps with a plain "Worked for" line under them. In the desktop and web apps.

- Unfolded "Worked for" sets what the agent said on its way apart from its steps: its words read as the chat's own text, and each run of steps between them stands on a quieter rail of its own under a line that counts them, in the desktop app and the browser.

- Listings made by Dusk Code's maintainers are shown as Verified with the check-mark seal, like every other signed listing, instead of Official; the official source is shown as Dusk Code Workshop.

- Each client lists only the plugins made for it: a plugin's `clients` (`gui`, `tui`, `web`) now narrows the Workshop and the installed plugins in the desktop app, the terminal and the browser, a plugin that leaves it out and brings a desktop interface counts as desktop-only, and a client name this version does not know no longer stops a plugin from loading.

- Desktop: while the sidebar lists chats as Recent, a new chat, temporary ones included, starts outside every project and works in the workspace folder; By project keeps starting them in the selected project.

- Checking one provider in Settings now reloads its models, balance and limits as well as its status, so the model menus list what it offers now. The browser's provider rows get the same Check button, with a checking state and the answer.

### Fixed

- In the desktop Workshop, cards on the New and Recently updated shelves open on a click and their Install button works again: a plugin shown on several shelves no longer shares one card state between them.

- A file an agent names in a chat, such as `src/lib.rs:3`, now opens from the folder that chat works in (its worktree, its project, its agents' worktrees, then its own folder) instead of the project picked in the sidebar or the home folder; the core finds the path, so the click and the full path under the pointer agree, `#L10`, `:line:col`, `./`, Windows separators and a repeated project name are understood, and a missing file says "File not found: <path> (looked in <folders>)".

- The play button beside the notification sound in Settings is no longer cut off.

- Clicking the eye beside a hidden key or token in the desktop chat no longer sets the text selecting as if the mouse were held down: a press on a control drawn inside selectable text starts no selection, and a selection always ends when the button comes up.

- Folding a project in the desktop sidebar is smooth and matches unfolding: its chats shrink and fade together inside the project, and the rows below close up as they go, with no jump or flash at the end.

- In the desktop app, the text of a step (its arguments and answer), of a thought and of the other plain rows in a turn shows the text cursor under the pointer, and its selection highlight follows the pointer while the mouse button is down, as an answer's text does, instead of appearing only once the button comes up.

- A plugin's `telemetry` hook now runs once a minute with an empty `events` list while the app is idle, so its own send interval and retries no longer stall, and on quit the core waits up to five seconds for the hook to finish so the last batch is sent then and not at the next start.

- The `plugin.install` and `plugin.remove` usage events sent to a plugin's `telemetry` hook name the plugin in a field called `plugin`; `name` is always the event's own name, as it was meant to be, and no longer replaced by the plugin's id.

- One Workshop item that this version of Dusk Code cannot read no longer hides the whole catalog. It is shown muted with a "Not compatible" badge, says whether Dusk Code needs an update or the plugin is outdated, and cannot be installed or updated to. Unknown fields in the list are ignored, and an item may name the oldest Dusk Code it needs with `min_dusk`.

- A message's tooltip, such as Fork from here, no longer stays on screen after the chat scrolled or grew under a resting pointer and the pointer then moved away. The tools under a sent message and the Unpin button of the pins list now fade out instead of being hidden, as an answer's tools already did, so their buttons still notice the pointer leaving.

- The live line of a running turn says again what its step does in the model's words: the description of the call that runs or is being written ("Run the cache tests with their output"), the same line the step's own row shows, with the kind still told by its mark. Thinking, and a call without a description, keep the fixed words (Thinking, Running a command). Since 0.79.2 the line said only the kind of the step. On the desktop this is the heading of the folded running turn and an agent's line in the agents window and its chat; in the browser the working row; in the terminal the status line and the live step.

- The locked serde, serde_core and serde_derive move from 1.0.229, which was withdrawn from crates.io, to 1.0.230.

- The category chips of the Workshop rail (All, Interfaces, Providers, ...) draw their label and count centred in the pill; the text sat low because of a top padding and a baseline alignment between the label and its smaller count.

- Desktop app: a Workshop listing shown in several sections of the landing (Most used, New, Recently updated, a category) no longer lights up in all of them when one row is pressed, and a click on its row in any section opens its details, not only in Most used.

- Clearing a goal while it runs (the Clear button or `/goal clear`) now stops the running turn and removes the goal at once, instead of letting the turn finish first.

- The pulsing dot of a running step or turn is exactly in the middle of the ring that goes out from it, on any screen scale and wherever the row falls.

- A model picked from the list now shows its real context window at once: the switch takes the catalogue the picker just read instead of asking the provider again, and the windows providers report are kept on disk, so a model seen before is right from the start instead of showing 128k until its provider answers.

- The chat search no longer filters the sidebar: it narrows only the results in its own window, and every chat stays listed in the sidebar while searching.

- Changing a setting while the model lists load, such as the context window on the Models page, no longer waits behind the providers: the core asks them beside its request loop, and the desktop shows the new choice at once.

## 0.80.0 - 2026-12-07

The first full release since 0.79.0: it also carries everything in the 0.79.1 and
0.79.2-beta.1 pre-releases, listed under them below.

### Added

- The Linux desktop app run as its AppImage updates itself as the macOS app does: Settings → Updates offers the release on the chosen channel, downloads `Duskcode-<version>-linux-<arch>.AppImage`, checks it against GitHub's digest and its own version, puts it in place of the running file with one rename, and restarts from it; a folder that cannot be written is named. The terminal client's update brings the AppImage along too. At its first start, and after each update or move, the AppImage puts Duskcode in the applications list (`~/.local/share/applications/duskcode.desktop`) with its icon in every theme size and as SVG; Settings → Updates can remove it from the list and add it back. The AppImage carries the icon in all sizes and `.DirIcon`, and on X11 the window shows it too.

- The Workshop shows how many times each plugin and pack was installed ("1.2k installs") on its card and its page, in the desktop app, the web client and the terminal, and the store sorts by it as "Most installed". The count is an optional `installs` field of a list's entry (the official list sums GitHub's download counts of each item's released packages when it is signed) and `Listing.installs` in the protocol, with `Order::Installs`; a list without a key cannot set it. Protocol 50.

### Changed

- The core accepts external clients from protocol 43 (the 0.79.0 apps, and the Compact, Slate and Project Graph windows) and refuses older ones with the version answer: since 0.79.0 the protocol dropped the ChatGPT sign-in, the traces setting and the `minimal` effort, and a scheduled task's project became optional.

- The answer's read-aloud button shows only its icon; "Listen" is its tooltip.

- The agent stays on the user's task. The chat and agent prompts now say to check work in the project with its own tests, build and commands, to use tools that reach beyond the project (the screen, a browser, a phone, a TV or another device, an MCP server's app) only for requests about them, and to stop and say what blocks it instead of exploring. A turn whose steps use only such tools for 8 steps in a row gets a note asking whether they still serve the request, since every new screenshot or page looked like progress to the loop checks (`RepeatRung::OffProject`). Protocol 51.

- The chat reads more calmly. The message box no longer takes an accent edge, by itself or
  while it is written in: focused, a soft glow comes up over a moment and fades as it is left
  (`appearance.composer_glow` still turns it off). The box is exactly as wide as the text
  column, and the text fades out as it scrolls down to it. A group of steps shows its latest
  step, which unfolds the rest; a finished turn says how long it worked as plain text beside
  its answer's buttons. Times in the chat read "5 minutes ago" by default, with the whole date
  under the pointer; `appearance.time_format` (Settings > Appearance > Time format) picks a
  24-hour clock, `dd.mm.yyyy`, `dd.mm.yy`, `yyyy-mm-dd` or `mm/dd/yyyy` instead. In the
  desktop app a right click on a picture in the chat saves it or copies it. Protocol 49:
  `Status.time_format`.

- The Project graph view moved out of the apps into the Workshop plugin Project Graph (`project-graph`): the desktop page, the web page and the terminal panel are gone, and the plugin draws the graph in a window of its own. `/graph`, `/graph update` and `/graph <path>` no longer send a prompt into the chat: the agent describes the project in a background run outside every chat, which a client starts, stops and reads (`ProjectRequest::GraphDescribe`, `GraphStop`, `GraphRun`, `Event::GraphRun`). `project_graph` now refuses a `record` that leaves the file or any node without a one-line summary, and `status` lists the files whose nodes have none. For plugins: a button action `window` starts a program of the plugin that opens its own window and talks to the core as a client, and `ProjectRequest::GraphEdges` reads the graph's edges resolved, a page at a time. Protocol 48.

- The models menu shows each provider's name whole: its usage limits are a ring of four
  quarters beside it, filled as far as its fullest window, with every window in the ring's
  tooltip, and its balance and limit bars sit at the top of its unfolded section. A scheduled
  task picks its model from the same list as the message box, with its search, providers,
  logos and favourites, and may run without a project, in the folder where chats without
  one work (protocol 53).

- Connecting a provider is redone in every client: the kinds come first as a short list (Custom, Anthropic, Google AI, and the kinds plugins bring), the chosen kind shows only the fields it needs, the address and key are checked as they are typed, the connection is tested by itself and says how many models it found, and Connect stays off until the form is complete. OpenAI moved out of the core into the Workshop plugin OpenAI (`openai`): the sign-in with a ChatGPT plan, its token renewal and plan usage, and the OpenAI API kind. A custom provider still reaches `api.openai.com` with a key. A provider saved as `kind: chatgpt` or `kind: openai` is kept as it is, and every client says "Install the OpenAI plugin from the Workshop to keep using your ChatGPT account" with a button to it; it works again once the plugin is on. For plugins: the `provider` contract lets a plugin bring kinds of model provider, each speaking `openai_compatible` or the new built-in `responses` API, with a key or with a sign-in its program runs (`sign_in`, `finish_sign_in`, `headers`, `models`, `usage`); see docs/plugins.md, Providers. Protocol: `ProviderKind` is the API (`OpenAi` and `ChatGpt` removed, `Responses` added), `ProviderType` names a provider's kind, `SettingsRequest::SignIn { kind }` replaces `SignInChatGpt`, and `Status` has `plugin_kinds`, `missing_plugins` and `usage_url` in place of `chatgpt` and `chatgpt_model`. Protocol 55.

  ### Fixed

  - A local model server can be named `http://localhost:<port>`, as Ollama and LM Studio print it; plain HTTP was allowed only to `127.0.0.1` and `::1`.

- The command sandbox moved out of Dusk Code into the Workshop's Sandbox plugin. Commands
  run unconfined unless a plugin confines them: a plugin's `command_wrapper` (with
  `permissions: {wrap_commands: true}`) gets every command the Sandbox mode or a team's
  worktree guard confines, with the folders it may write in, and runs it confined. The
  Sandbox mode is offered only while such a plugin is on; a chat set to it without one asks
  before each command, and a config that chooses it says once where to get the plugin. The
  plugins' own sandbox stays in the core. Protocol 54.

- Settings and sidebar polish in the desktop app. A project row's new-chat and edit buttons fade in only under the pointer or the keyboard (the web app too). Collapse all projects turns its icon between folding and opening arrows, and a project's chats fade in and out as it opens and folds. Settings > Limits keeps changes waiting until Apply, with Discard beside it; leaving the page keeps them waiting. The Screen Recording test's picture fades after 5 seconds; testing again shows a fresh one. Settings > Notifications chooses the notification sound from the system's sounds (`notification_sound`), with a button that plays it. Settings > Advanced chooses where Cmd+click opens a text file from a chat: the system, or an editor found on this machine (VS Code, VSCodium, Cursor, Zed, Xcode, Sublime Text, Nova, JetBrains IDEs), at its line where the editor takes one (`open_files_with`). Protocol 52.

### Removed

- Telemetry export is gone: the OpenTelemetry crates, the `logging.traces` collector setting, its row in Settings > Advanced on desktop, web and terminal, and `SettingsRequest::TracesEndpoint` and `Settings.traces_endpoint` from the protocol. Logging stays the plain log files under `logs/`, with their switch, `DUSKCODE_LOG` level and rotation. A `config.yml` that still has `logging.traces` loads as before; the key is ignored, said once in `core.log`, and dropped the next time the file is saved. Whoever wants telemetry can bring it in a plugin. Protocol 50.

## 0.79.2 - 2026-12-06

### Added

- Desktop and browser: each of your own messages shows when it was sent, in the computer's
  local time, beside its buttons under the pointer: `14:32`, or `Dec 5, 14:32` for another
  day. Settings, Appearance, "Show my message time on hover" (`appearance.message_time`)
  switches it off; it is on by default.

### Changed

- The desktop composer's model button opens one menu: favourite models on top (star a model to keep it there), then the models by provider in sections that fold, a `custom` section at the bottom for a model typed by name, and under them an effort slider from low to max that marks only the levels the model's provider takes. Models and providers carry their maker's mark, in the menu and under the composer. The carets beside the access, the mode and the model are gone. The `minimal` effort is no longer offered; a config or a chat that holds it reads as `low`. `custom` is a reserved name: a new provider or a typed model may not take it, and every client says so in its form; a provider already named `custom` keeps working. The composer's glow on focus fades in and out, and Settings → Appearance can turn it off (`appearance.composer_glow`, on by default).

- A team's plan takes detailed tasks: a task's text, its acceptance and its brief may each
  be 10000 characters long, where they were held to 600, 600 and 1200. Settings, Limits,
  "Plan text limit, characters" (`limits.plan_text_chars`, 1000 to 50000) changes it, and
  the refusal the lead reads for a longer text names the limit as it stands.

- The sidebar's head holds its icons: the Archive moved up from the foot to stand beside the temporary chat, and both light in a rounded square under the pointer and stay lit, filled, while on. A second press of the temporary chat's button before the first message makes the chat a kept one again. A project is edited through a pencil instead of three dots. The name "Duskcode" is drawn the same everywhere it stands as a name (the header, the setup assistant, What's new, the browser's sign-in), with "Dusk" in a sunset of amber, rose and iris that is darkened on light themes.

- Desktop and browser: a finished turn's "Worked for …" line now stands under the answer,
  at the end of its row of actions, and stays in sight. A click opens the turn's steps
  right under that row. While a turn runs its line stays above, as before; a turn that ends
  without an answer keeps it there.

### Fixed

- Desktop: a subagent's chat window scrolls up while the agent works. Read near its end,
  it used to take the reader back to the newest line on every redraw. It follows the end
  only while it is read at the end, and a round button goes back there, as in the chat.
  The window now keeps one height instead of growing with the chat.

- The live line of a running turn says only what kind of step the model opened last and still runs, in fixed words with that kind's mark: Thinking, Answering, Reading, Editing, Searching, Running a command, Browsing the web, Using the screen, Working with agents, Updating the plan, and Working for a tool it does not know. The model's own words (a call's description, the title of its reasoning, a file's path from a call still being written) no longer stand there in any client, nor on the heading of a running turn or an agent's line in the agents window; a call's description stays on its step's own row. On the desktop this gives the running turn's row back its look of a row that unfolds: the description had taken the place of its heading. A call the model is still writing, such as a file that takes minutes, now has its step's row from its first piece in every client, where before nothing stood in the chat for it until it was written to the end.

  Desktop: a sent message with a list, a quote or a table no longer runs under the row after it. Its bubble took its width from its words, a list's rows were given their height with the words on one line, and so the message was drawn taller than its place in the chat: the live line of the running turn stood over its last lines. Such a message now takes the full width of a sent message.

- Desktop: the message history beside the composer belongs to the open chat. A new chat, or
  one still being opened, no longer shows the previous chat's entries as dead "Message"
  rows, and the button to the newest message no longer stays over a new chat.

## 0.79.1 - 2026-12-06

### Added

- Desktop and browser: the final answer of a turn shows when it was received, in the
  computer's local time, beside its buttons under the pointer: `14:32`, or `Dec 5, 14:32`
  for another day. Settings, Appearance, "Show answer time on hover"
  (`appearance.answer_time`) switches it off; it is on by default.

- Desktop: the first run is a setup assistant of six short pages, each with one decision and
  each skippable: a model, how much freedom the agent has, what it may use, and the
  permissions of your system. Freedom is one choice of three presets (Ask first, Balanced,
  Full trust), each saying exactly which settings it sets, with Customize for the settings one
  by one; Full trust is a choice like the others. A new Permissions page (Settings, under
  Safety, and the fifth page of the setup) lists Screen Recording, Accessibility, Microphone,
  Notifications and Files and Folders with what each is for, whether it is granted, a button
  that shows the system's prompt or opens the right pane of System Settings, and a test where
  one is cheap (a thumbnail of a screenshot, a second of the microphone, a notice). The list
  checks itself while it is open, marks as needed only what you switched on, and never holds
  you up; "Run setup again" is on the same page. A screen tool or a dictation that fails for
  a missing permission now says so with an "Open Permissions" button. The protocol is 45: with
  interface plugins and plugin buttons it gained the permissions report and its requests,
  and the presets, for the other clients to use.

- The desktop app can open with a plugin's interface in place of its own window. Settings →
  Appearance → Interface shows the chosen one and opens a searchable list of them (Native
  first, then each interface plugin with its authors, tier and what it asks for; type to
  filter, Up and Down move, Enter picks); the app menu's "Switch Interface..." opens the
  same list. Choosing a plugin starts the app again in it, "Open now" starts it beside the
  native window. With a plugin's interface the app shows no window or Dock icon of its
  own, answers the interface's `open_link`, `reveal`, `edit` and `use` host lines, and
  opens the native window with one line when the interface cannot start or ends badly;
  starting the app again while it runs so opens the native window on the list.
  `--native` and `--interface <name>` choose for one launch (`--workbench` is
  `--interface compact` for one more release). The choice is kept in
  `desktop-interface.json`; what 0.79.0 saved there still counts, so a Compact user lands
  in the `compact` plugin once it is installed.

- Interface plugins: a plugin can bring a whole desktop interface with `interface:` in its
  `plugin.yml` (a command, a title, and the needs `terminal`, `file_write`, `mcp_config`).
  Switching it on agrees to a line for its window and one per need; an update with a need
  more stays off until switched on again. The Workshop lists such a plugin as
  `kind: interface`, which older apps leave out. A listing may name several authors in its
  author line, such as "Duskcode, fuad00"; it is Official when the first is a maintainer,
  and the card shows them all.

- Interface plugins can be started: the server starts a plugin's interface program
  confined, lets it in by its hello (protocols 39 to 45, refused with the versions
  otherwise), attaches it with the interface scope and carries the protocol over its
  stdin and stdout, with the caps of the shared-core socket. Its host lines `card`,
  `picture` and `pdf` are answered with the checks of the browser's routes; `open_link`,
  `reveal`, `edit` and `use` are handed to the app that started it. `docs/plugins.md` has
  a walkthrough, "Write an interface plugin", with an example plugin in the repository
  and a runner, `cargo run -p dusk_server --example interface -- <plugin>`.
- Switching on an interface plugin also agrees to the line "reach any address on the
  internet from its window": a web view loads through a system service outside the
  plugin's sandbox, so its network rules do not hold for what the window loads. On Linux
  an interface program is told where the display is.

- Plugins can add their own buttons to the window. A `buttons:` list in `plugin.yml` puts a button in the header, the rail, beside the message box or in a chat's menu, and a press runs one of the plugin's programs with the current project and chat, opens one of its panels, sends a prompt or slash command to the chat, or opens a link. The desktop app draws them with pins and a menu for the rest; the terminal has `/buttons` and `/button plugin/id`. See "Buttons" in docs/plugins.md.

### Changed

- The context ring beside the message box and the Overview's context follow a running turn live. The request is counted when it is sent, a streaming answer adds its estimated size about once a second until the provider's count replaces it, and a running turn tells the figure again at least every 5 seconds, so a long tool run or a wait no longer leaves it stale. In the browser the ring now runs to a new value instead of jumping, and the desktop Overview asks for the context's parts at most once every 3 seconds while the headline figure stays live.

- A browser may now read a project's Git history and a commit's patch, stash and pop, add and
  remove remotes, delete a merged branch, and read the usage report: these are ordinary
  project and report requests, no longer held for the Compact window. The core has a scope for
  desktop interfaces brought by plugins: what a browser may do, plus the terminal, file
  writing or MCP config text for each need the user agreed to.

- Desktop: while Settings is open, its pages and search stand in the sidebar in place of the chats, and the page uses the freed width. The Home button at the top of that sidebar, or Escape, goes back to the chats and the last page shown. With the sidebar hidden, the page still draws its own menu.

- Desktop and web: the icons are Phosphor's Regular weight (MIT) in place of Lucide's, one 1.5 px stroke with round caps and joins at every size, and what is chosen or on (the shown place in the rail, the open settings page, the inspector's tab, the open side panels, the Archive, the Plugins menu, quiet mode) draws the same icon filled, beside its highlight.

- The default Dusk Dark theme is now "embers at dusk" in the desktop app, the web page and the terminal alike: an indigo evening sky a little lighter than before, warm paper-white text, and an amber accent for what you act on (buttons, focus, selection, links). A muted iris marks who speaks: the Dusk name, agent names and the mark of an agent at work; on the web page the caret of an answer being written fades from amber into iris. Warnings are a greener straw so they no longer look like a button, red and green are further apart for colour-blind eyes, and every text colour reads at WCAG AA or better on every surface, including the terminal's two that fell short.

### Fixed

- Desktop: scrolling up a long chat no longer stalls on each long answer it reaches. The rows above the reader are parsed, highlighted and laid out once in idle frames before they scroll in, so the worst frame drops from about 33 ms to about 13 ms.

- Desktop: a plain click on a link in the chat works again. A web or mail link opens in the
  default browser or mail app; a file, in backticks or as a link, and a file attached in the
  composer are shown in Finder, selected in their folder (Cmd+click still opens a project's
  text file in the viewer). Before, a click on a file did nothing, and a right click opened
  a link.

- A model whose provider does not list its context window, such as OpenAI's gpt-4.1 (1M) or the GPT-5 family (272k), no longer falls back to 128k and compacts too early: the window of known model families is used, and a size set in the settings still wins over it. Window sizes are read from more model lists (vLLM, Mistral, LM Studio, numbers sent as text), and a model list that names a size twice is no longer lost whole. A request a provider refuses as past the model's window with a plain 400 (OpenAI, Anthropic, Gemini, llama.cpp) now compacts and retries instead of failing the turn, and the window it names is taken for that model from then on. A model chosen while its provider was slow to list models gets its window once the list comes.

- Updates understand pre-release versions such as `0.79.1-beta.1`. The dev channel now offers a pre-release by its tag, and a pre-release build no longer takes every release for a newer one: versions order as semver has them, so `0.79.1-beta.1` is newer than `0.79.0`, older than `0.79.1-beta.2`, and older than `0.79.1` itself. The stable channel still follows full releases only. A pre-release can install its resources, and the packaging scripts take its version.

- Desktop: a running turn shows one live line instead of two. The heading of the group the turn works in now carries the working row's mark, the model's words for what it does, time, tokens and step, and unfolds its steps; the words are cut first so the time and step stay in sight. The steps and the To background button of a running command show only when the turn is unfolded, where the button no longer blinks as the words change. Before any step, after an answer's text, and in a subagent's window while its step runs, there is still only one line.

### Removed

- The Compact desktop interface leaves the Dusk Code repository: it is moving to the Workshop as the official `compact` interface plugin by fuad00 and Duskcode, and the desktop app opens its native window until that plugin is installed. The desktop app no longer links a WebView (wry, tao, muda, rfd) and the `compact` cargo features are gone; `~/.config/duskcode/compact-ui.sqlite3` is no longer read and can be deleted.

## 0.79.0 - 2026-12-05

### Added

- The live status can say what the model is doing right now in its own words: tool calls (commands, file reads, searches, edits, plans, agent requests) carry a short optional `description` such as "Find where sessions are created", and while the model thinks the title of its latest reasoning section is used. The protocol hands it to every client as one masked line, `Work::description` for the live indicator and `Tool::description` on each step; a step's detail now shows the command or path rather than the description.

- In the desktop app the sidebar and the side panel are resized by dragging their inner edge, between a minimum and 40% of the window, and keep their width across restarts. The sidebar and side panel buttons (and their shortcuts) leave quiet mode, and resting the pointer on a chat's title for two seconds shows its full title.

- The subagent models in Settings (Strong, Default, Weak) are picked from the same searchable list as the model for new chats: typing filters by model and provider name, Enter picks the first match, and "Same as the chat" stays first.

### Changed

- Open chats, files, Git and model settings in the desktop workbench by choosing Compact in Settings → Appearance → Interface. The app reopens automatically. Compact is in the macOS release; Linux release builds leave it out, so they do not need WebKitGTK, and a source build adds it with `--features compact`. The native desktop workspace opens by default and uses short transitions for navigation. On macOS the Dock badge counts turns that finish in the background and clears when the window regains focus.

- Deleting a chat ends it at once: its turn, its agents and team, its background jobs and the commands run from it stop together, and the desktop app takes the chat away as soon as the deletion is confirmed instead of waiting for the core. A task on the chat's board can be deleted by hand with the cross on its card, in the desktop app and on the web; one the team is working on is refused.

- Desktop: while a turn runs, the working row, the turn's heading, a subagent's own chat and its line in the agents window say what the model does in its own words ("Find where sessions are created", or the title of what it is thinking about) instead of "Running a command" or "Thinking", cut with an ellipsis on one line and whole under the pointer. A step that carries a description shows it as its title, with the command or path beside it; a step without one looks as before.

- The terminal says what the model is doing in its own words: the status on the message card and the folded run line show the running call's description or the title of the model's reasoning instead of "thinking" or the tool's phrase, cut to one line on a narrow terminal; each step row is titled by its description, with the command or path it runs on muted beside it. Steps without a description look as before.

- The web client says what the model is doing in its own words: the working row under a running turn shows the call's description or the title of the latest reasoning section instead of a bare "Thinking" or "Running a command" (full text on hover), and each step is titled with its description, with the command or path still beside it.

- In Main mode the plan steps aside: the desktop app hides the plan card over the composer and the Plan module of the side panel, and the web client hides its plan strip. "Show the plan" in the chat's menu brings it back until the mode changes again. The Arbiter module of the desktop side panel shows only while the chat is in arbiter mode.

- Links to files in the desktop chat open: a picture, a PDF or another file opens in its own app, a text file of the project in the viewer, and a folder or a program is shown in Finder. This covers file:// links, paths in links and absolute or ~/ paths in code, and mail links now open the mail app.

- The web page takes the desktop's control sizes and spacing: inputs, selects and form buttons are 36 px, a list row's buttons 32, fields and buttons no longer touch, full pages are one centred column of 880 px, About me and snippets are labelled forms on cards, the Connect a provider form has one labelled field per cell with full placeholders, the models' search heads their card, and a provider's Show all and Hide all are real buttons. Long user messages and tool outputs fold to their first lines with Show more and Show less, code blocks over 14 lines fold with "Show N more lines", projects in the side panel fold one by one or all at once (kept in the browser), and nested groups in Customize, Agents fold.

### Fixed

- The context ring beside the message box and the Context section of the Overview now show the same figure and follow it as the chat works: the core counts a chat's context in one place and tells it after every model call, every batch of tool results, a compaction, the turn's end, `/undo`, a model or context-window change, and to a client that joins a running chat, instead of only when a turn ends. The Overview reads the used and free space from that count, as the ring does, on desktop and on the web.

- A picture or file attached to a message written while the agent works now goes as an attachment when the queued message is sent. Its path used to lose the line break before it in the queued row and reach the model glued to the text.

- Sending the agent's running command to the background (Ctrl+B in the terminal, the button on the running step in the desktop app) failed with "background job launch has no matching recorded call"; the command now goes on as a background job.

- A turn on a local model server (llama.cpp, LM Studio, Ollama, vLLM and others) no longer fails with "cannot store the tool calls: UNIQUE constraint failed" when the server gives tool calls an empty ID or reuses one, such as `call_0` at every step: such a call gets a fresh ID, used for its result, its record and what the clients show.

- Switching chats quickly on the web page could stop it with an empty transcript, when a scroll to the end of the chat just left ran after its list was gone.

- A project whose folder is not a git repository no longer shows an empty branch choice and a Review all button whose click covered the page with git's usage text. The web page and the desktop's Git panel say the folder is not a repository and list the repositories right inside it (hidden and vendored folders skipped), each with Open as project; Review all outside a repository now answers "This folder is not a git repository." and the web page shows a failed review as one line in place, with Refresh.

## 0.78.3 - 2026-12-03

### Changed

- The desktop app sizes its controls by role: inputs, selects and the buttons of forms, dialogs and Settings rows are 36 px tall, buttons inside list rows 32 px, toolbar buttons 28 px, with the text at the size it was. Archive, Scheduled tasks and Settings centre their content in one reading width, and the right column no longer squeezes its titles a letter a line while it slides away.

- In Settings → Models, the Show and Hide buttons and the search of a provider's unfolded models are taller and easier to hit; their text stays the same size.

- The web client takes the desktop app's look: the same type scale, spacing, radii, hairlines and raised cards, the desktop's sidebar and header geometry, settings sections as cards, the agents of Customize as aligned rows in one card, a composer whose buttons stay in one row, quiet step lines in the chat, and empty pages that say what goes there with the one thing to do. The theme list in Appearance shows each theme's colours again, and everything the page coloured or placed inline (theme swatches, plugin cover colours, the subagents' mascots, the team bar, the pull request card's place, the project graph's indents) is drawn again: the page's security policy had refused it.

### Fixed

- In Settings → Models, the wheel over a provider's list of models scrolls only that list, not the page behind it.

- The web client no longer stops responding after switching between settings pages or opening a settings search hit.

## 0.78.2 - 2026-12-03

### Added

- Chats and projects can be archived: they leave the sidebar, nothing in them runs, and the Archive page (desktop, web and the terminal) restores them or deletes them for good. Archiving one at work asks first and says what it stops; a message queued behind a stopped turn is kept unsent. In the terminal's chats list `x` twice archives a chat and `A` shows the archive.

- Desktop and browser: a step that changed a file shows its diff in the chat (the file, `+N −M`, the hunks with `+` and `−` marks and the rewritten part of a line in bold; a long diff unfolds), and an approval for writing a file shows the proposed diff in its card.

- An approval request can carry the proposed change of a file as a diff (`ApprovalRequest.diff`), and every client's working line names the file while an edit's call is still streaming ("Writing src/main.rs").

- Terminal: an approval for writing a file shows the proposed diff above the choices, drawn like the diff under a step and paged with PgUp/PgDn when it is long.

- The agent edits files with tools of its own instead of shell commands: `edit_file` replaces one exact piece of a file (it must be there once, or `replace_all` changes every occurrence) and `write_file` writes a whole file. Both need the file read first and refuse one that changed since, keep its line endings, byte-order mark and permissions, stay inside the project like `read_file`, and record their change in the ledger, so `/diff` and the diffs under a step show it. Outside the project the approval shows the proposed diff. Team members have both tools in their own worktree. Commands still change files and are recorded as before.

- API keys and tokens in a chat (`sk-…`, `ghp_…`, AWS ids, JSON web tokens, private key blocks, `Bearer` tokens, values of names such as `API_KEY`) are drawn hidden as their first characters and a fixed run of dots, in the desktop app, the web page and the terminal. An eye beside a key shows it (in the terminal, `v` on a selected message or a click on the key); copying a message still copies it whole, and the message box shows what you type. "Hide keys in chat" on the Secrets page turns it off.

- A NanoGPT provider shows its account balance in dollars, read from NanoGPT's balance endpoint like the balance of DeepSeek, Kimi and OpenRouter.

- A Project graph page in the desktop app and the web page: pick a file and see its functions and types as a honeycomb, leaves apart from the ones that call out, with the files it reaches around it; click one to walk on, with Back, Forward and a breadcrumb. A tree view shows what a node calls and, upward, everything that uses it, level by level. The side panel shows a node's description, tags, line and edges, opens the file at that line, and lets you correct a description or remove a wrong edge; the agent keeps your correction while the file is unchanged. In the terminal the same graph is a `/graph` panel of text.

- The project graph is a description the agent writes on request and you can now read. `/graph` in any client asks the agent to describe the project file by file (`/graph <path>` one file or folder, `/graph update` only the files that changed since); it reports progress and waits for "continue". Each record says what a file is for, its functions, types, traits and constants with a line each and tags such as entry, serialize or storage, and what calls, implements, reads or writes what, inside a file and across files. A record keeps the commit it was written at, and the graph says what it was built from, how many files are described and how many went stale. The agent asks the graph who uses a function before changing it and records the files it changed. Nothing parses code: the graph holds only what was recorded, and recording in a folder that is not a project yet saves it as one.

- A stopped team records who stopped it: the chat's log says "Team ended (stopped by you)" or "(stopped by the lead)", and the team's end line in the chat says the same.

- For a terminal inside an editor: `duskcode --compact` (or `DUSKCODE_COMPACT=1`) keeps the small-screen layout at any size, Ctrl+G and Ctrl+[ stand for Esc, and `/help`, `/sidebar`, `/agent`, `/background` and `/reply N` do what F1, F2, F3, Ctrl+B and Alt+N do. A dragged window is redrawn once it rests, and `DUSKCODE_COLORS=256` brings the default look to the 256-colour palette.

- The terminal shows what a step changed in a file right under the step, as a diff: the file with its `+` and `−` counts, then the changed lines with their marks, a line of context and line numbers where the width allows, and the part of a rewritten line that differs in bold. A long diff shows its first lines and counts the rest until the step is unfolded; a turn that changed files ends with one line that sums them up. The same shows in a subagent's view.

- In the terminal, a line typed as `!command` runs in the chat's folder instead of going to the agent: the box shows a `$` prompt and where it runs, the output shows in the chat with its exit code, and Esc or Ctrl+C stops it. The agent does not see it. `\!` at the start sends a message that begins with `!`.

- In the terminal you can write to a subagent directly: its view has a box, and what you send goes to the agent's own thread, where it answers (an agent at work reads it at its next step, a finished one starts on it; Up takes an unread message back). Its chat is told what was said without being started by it. On a small screen the agents are a strip over the message box, each with a mark of what it does, and an agent's view takes the chat's place under a line that starts with `main`; Tab hops between the views. In an agent's view, stop is now Ctrl+S and clear Ctrl+X.

- Usage windows for more coding plans, read when the provider is checked: Z.ai and BigModel's GLM Coding Plan (5 hours, week, MCP calls), Chutes (requests per day), Synthetic (weekly credits, hourly searches), Kimi For Coding (week, 5 hours) and MiniMax's coding plan (5 hours, week). These providers do not document the endpoints; the readers follow what other open-source clients use, show nothing if an endpoint changes or fails, and never affect the provider's health, balance or chat.

- Providers that report usage windows (a NanoGPT subscription's daily and weekly tokens and daily images, an OpenRouter key's daily, weekly or monthly spending limit, the ChatGPT plan's 5 hours and week) show them beside the balance in every client: small bars such as "day 62%, resets in 5h 40m" in the provider settings and the terminal's /model, the shares in the desktop model menu, and what was used of how much in the limits card; a window turns amber at 80% and red once used up.

### Changed

- The terminal chats list leaves out the UID line on short screens; `y` still copies it.

- Desktop and browser: the diffs of file edits under the steps of a chat are off by default; Settings, Appearance, "Show edits as diffs in chat" (`appearance.edit_diffs`) draws them. The proposed diff in an approval card always shows, and the terminal client always shows the diffs.

- Only the standard install, `~/.config/duskcode` in the account's own home, keeps its keys in the system keychain. A run under another HOME, such as a throwaway one for screenshots, keeps its provider keys in its config file and no longer reads, changes or, on removal, deletes the keys of the standard install; `DUSK_SECRETS=keychain` gives a deliberate second install a keychain entry of its own. Tests and evals never touch the keychain.

- When a provider refuses a request because a usage window it reported is used up, the error names the window and when it resets, such as "the weekly limit is used up; it resets in 3d 4h", and carries the provider's own words; a turn waiting on it waits until that reset rather than retrying every minute.

- The prompts of the built-in modes (MAIN, PLAN, ORCHESTRATOR, TEAM) are rewritten: when to act and when to ask, verified against guessed, safety, and one answer shape for every mode: the outcome first, then what changed, what was checked and what is open, with an optional one-line "Insight" note for a non-obvious finding. These shared rules live once in `prompts/ROOT.md`; a mode's prompt takes them in where it has the line `{shared_rules}`, and a mode of your own can use that line too. Agents' rules are clearer and their reports name what was not checked; the built-in general agent now gets those rules in place of the chat's.

- Desktop: motion has one language. A row's highlight and the chosen row's fill fade under the pointer instead of switching; windows, context menus, the composer's menus, the rail's panel and notes now leave with a short fade the way they came, and take no clicks while they go; the three context menus fade in like every other menu; the button to the newest message glides there; a new chat's row fades into the list and a deleted one fades at once.

- The built-in modes' prompts are tuned and shorter: a vague request ("clean up", "improve") now gets one question with concrete options before anything changes; deleting, overwriting and pushing happen only as far as your message names them; statements about files, command results and the app come only from what was read or run; answers stop after the answer, with no closing offers or appended notes; and the "Insight" note is a rare exception.

- In the terminal, quitting with chats at work says how many work and that they stop; Ctrl+Q then asks for a second press as Ctrl+C does.

- Desktop: motion is smooth at the display's rate. Turning rings, the mascot, meteors, fireflies and the arbiter's sphere draw every display frame (60 or 120 Hz) instead of 30 times a second while the window is in front; fades stay on a 30 fps grid, and a window off screen draws nothing. The context and plan rings run to a new value instead of jumping, a note and a window's shade fade in, fades that ran at an even pace now ease, and Appearance has a "Reduce motion" switch beside the system's own setting.

- With the agents strip over the empty message box (no sidebar), Tab opens an agent as F3 does; Esc, then Tab switches the mode, and Tab over typed text still switches it.

- Commits a team makes have a short subject, the task's first sentence without backticks or absolute paths in at most 72 characters, with the whole task in the body. A task without a gate whose branch merges cleanly lands with one merge commit, without the extra sync commit before it.

- A team member sent back to resolve a merge conflict is told that the result must keep both tasks' changes, to leave the conflict and report it as blocked where both cannot stand so the lead decides, and to name any line of the other task that is not in the result. The critic is told which tasks had a conflict resolved by their member after review, and to check that both changes are there.

- In the terminal, the team's merge question in the chat is answered by typing `y` or `n` and pressing Enter; a single letter no longer merges, so a message that starts with `y` is never taken for the answer.

- In a git repository every team task that names files works on its own branch without the lead asking for it, so parallel tasks no longer write straight into your checkout. A lead that wants a task in your folder sets `isolated: false` with a reason (`in_place`), and such tasks run one at a time.

- In the terminal, Esc in a chat whose team is running asks "Stop the team? y/n" with the members at work, and only `y` stops the chat and its team, as the Team window and the other clients already ask before a team stops.

- The terminal client fits any size, down to a small split inside an editor: below 84 columns or 18 rows panels open as full-screen sheets, below 38 columns or 10 rows the message box loses its card and the tabs show as `2/5` with the title, and under 16 columns or 4 rows one line says whether the chat works, asks or is idle. An approval or a question is always read whole and answerable; a keys line that does not fit ends in `F1 more`, which lists every key; the help scrolls and wraps.

- Installing an update from either app now updates the other one too when it is installed on this machine: the terminal client from the desktop app, the desktop app from the terminal client, with the same download and checks each uses for itself. The update windows show a line per app (`Terminal 0.78.1 → 0.79.0`); when the other app cannot be updated, the running one still is, and the answer says which app stays old and how to update it. An app replaced while it runs offers its restart.

- `duskcode --update` now also updates the desktop app when it is installed, never starts the core, and reads only the update channel from the settings file, so it works when duskcode does not start because another app wrote a newer config or database. `duskcode update` does the same, and `--check` only says what would be updated. It prints each step in plain lines; exit code 0 when everything is current afterwards, 1 otherwise.

### Fixed

- A team member that works again after its first turn, as on a rework, shows as working with a timer that runs for that turn in every client.

- The terminal archive names a chat by its project or folder and counts its messages as the chats list does.

- In the terminal chats list, `x` twice archives a chat that another tab holds: that tab starts a new chat and says why. Messages of the list, such as a refusal, now show in the list instead of under it.

- A turn whose end cannot be saved because the session database stays busy no longer ends the chat: the save is tried again, and if it still fails the chat says "Could not save the turn: the session database was busy. Your message is kept — press Send again.", stays open, and writes the kept answer before the next turn.

- After a restart, a turn that closing the app cut off reads "Interrupted — the app was closed while this ran" in every client instead of only a failed step.

- A model call cut for thinking too long, or ended without the provider's count, adds what it streamed to the thinking and output counts.

- The terminal and the desktop app open at the same time no longer fail with "database is locked": the session database is in WAL mode, every write takes its turn and waits up to ten seconds for the other app instead of failing at once, and two apps started together no longer race to set the database up.

- Below the smallest terminal size the one-line state stays on one line.

- On macOS an update no longer asks for keychain access again. The keychain knows a program without an Apple team id by the hash of one build, so every new version was a stranger to it, whatever certificate signed it; the keys are now kept through the system's `security` tool, which every version of the desktop and terminal clients reads without a question. The first start after this update asks one last time ("Duskcode wants to use your confidential information"), moves the keys over and removes the old item; versions older than this one no longer find the keys.

- The terminal sidebar line "last turn · N calls" counts the calls of the turn its time is of; it counted every call of the chat and grew turn after turn.

- A subagent or team member, such as a reviewer or the completeness critic, shows its tokens and model calls as each call ends rather than only when its turn ends, and leaves "planning" once its first calls ran unless it reports its own phase.

- A model call whose stream goes silent fails after the model timeout as "the provider sent nothing for N s", and is tried again when none of its answer was shown yet; a model timeout above 120 seconds is no longer cut at 120 by the connection.

- When a provider refuses a request, its own message follows the error line for every kind of refusal, with anything shaped like a key taken out; a refusal that names the model, such as an unavailable or misspelled model, now says the model is not available instead of blaming the key. `/model provider/name` with a name the provider does not list still switches, and says the name is not in the provider list.

- Quitting the app while a chat works no longer records the turn as stopped by the user: the next start goes on with it, or asks Continue, Check first or Stop when a cut-off call may have taken effect, as after the process was ended.

- A model call that keeps thinking without answering no longer hangs a turn: reasoning that repeats itself, or that runs past three model timeouts (at least three minutes) or about 120k characters with no text or tool call, is cut and tried again once at a lower effort, and a subagent card's think count grows while it thinks.

- Lines forwarded from team members no longer turn a commit hash into `<redacted>` ("committed as `<redacted>`", "main=`<redacted>`") or a short relative folder path such as `r1-worktrees/team-241c2994`. A run of 7 to 64 lower-case hex digits is a hash unless a word such as `token` stands before it, and a path of lower-case names is read segment by segment; keys of any other shape are removed as before.

- Lines forwarded from team members lost file paths ("Created `<redacted>.txt`") when a folder in the path looked like a key. A path is now read one segment at a time: its separators and file name stay, a UUID, hash or lower-case id that names a folder is kept, and only a segment that is itself a key is replaced; a key next to a path is still removed.

- Cleaning a stored text a second time no longer changes it: a key after a dot (`a/b.sk-…`) is no longer taken for a file's extension that keeps the run before it, and a word cut by a field's limit is dropped whole instead of leaving a part that reads as a key.

- A turn that goes on by itself after a restart says "Resumed after the app was closed", and the terminal's quit warning says the next start goes on with the work or asks if it comes late.

- The secrets page of an install outside the standard folder says it keeps its keys in its config file, not that no keychain was found.

- The terminal Settings > Secrets page no longer says values are kept out of the config file when this install keeps its keys there.

- A message sent to a chat whose run stopped on an error starts the chat again, in every client, instead of failing with "thread has ended"; the desktop's "Send again" now sends instead of only putting the text back in the box.

- In the terminal settings, `d` resets the effort and the subagent models right after they were picked, and every footer names switching the same way.

- Settings search finds a row by the words the pages show and common synonyms, such as "bell" for the notification sound, ranks a page whose name is or starts with the words first, so `/settings access` opens the approvals, and says "Nothing found" when nothing matches.

- A skipped question no longer reads as leave to decide: the agent is told the user declined to choose, does nothing that needed the answer, and says what it would need.

- The terminal status bar shows the folder and git state of the chat on screen, also after a restart in another folder, and reads git again right after a team delivery.

- A final answer with a suggested next message ends the turn, so the answer is no longer written twice.

- Text the model writes after suggesting the next message shows as its own paragraph instead of being glued to the end of the answer.

- In the terminal, the status line's folder and git line, and the team, switch with the tab at once, and the idle screen no longer starts while any chat has a turn, team, job or question going.

- When a team ends, the question to merge its branch is asked in the chat itself, above the message box: in the terminal `y` merges and `n` keeps the branch while the box is empty, and the desktop and browser apps show it with Merge and Keep branch. It was shown only in the team's tasks, so the lead's "the app has shown you the merge card" pointed at nothing; the answer is now also said in the chat.

- A lead can no longer route around the user's one approval for a team's work. A task that asks to merge or push into your branch, and a gate that runs a git command which moves a branch, are refused with the reason; the gate of an isolated task runs under the same guard as its member and cannot write into your checkout. When you write "merge it", the lead's new `deliver` action shows the merge question again and merges nothing, and a suggested reply to merge is not offered while the question is asked.

- An isolated task whose branch had no commit was shown as merged. The merge queue now hands such a task back to its member ("nothing was committed on your branch"), holds it for the lead after two tries, and never counts it as a merge. Only a task that owns no files, such as research or a check, completes without one: it shows "no changes" in every client, and its empty branch and worktree are removed.

- The lead reviewed an isolated task by looking at the project folder, where that task's work is not. The line that asks for its review and `tasks` show now say that the work is in the task's worktree and name it, with the commands to read its diff there.

- When a team ends, branches and clean worktrees it left that hold nothing of their own are deleted (never forced), and after the user keeps the team branch, task branches already merged into it go too.

- A team member whose branch held nothing was told to "make the changes" for its files and made one up, which was merged while the lead reported that nothing changed. It is now told to make the change only if its brief asks for one, else to answer "no change needed", which goes to the lead as a question and lands nothing. A task without files that changed nothing is shown as "no changes", and at the end the lead is given the list of files that landed, read from git.

- A task skipped or failed after it entered the merge queue no longer shows "in merge queue", and a failed task line counts every attempt with the right plural.

- A team that stalled no longer loops. A line of a task's second try could be lost under the id of its first, so the team ended as stalled at once and its lead ran it again; the third stall in a row with no task finished now ends the team without waking the lead and says so, the same plan is not run again until a task in it changes, and "Nothing can start" is no longer written while the lead is still changing the plan.

- In the terminal, Esc while a team works with the lead idle asks "Stop the team?" again, and `s` then `y` in /team stops the team.

- A team member on an isolated task could leave its worktree with `cd` and write into your own checkout, and the task was then accepted. A member is now told only of its worktree (its card and its "where you work" lines name that folder, not the project's), a command that changes directory into your checkout or another task's worktree is refused before it runs, and on macOS every command of such a member runs under a guard that denies writes there in any approval mode, while reading stays allowed. A file that reaches your checkout anyway holds the task for the lead with the path named and is named again when the team ends; the core never moves or deletes it.

- Inside an editor's terminal (Neovim, Vim, VS Code, Zed, JetBrains, Emacs) duskcode no longer waits 4 seconds at start for answers to its graphics and keyboard queries that never come, and the tab title is written only when the chat's state changes instead of on every turn of the spinner. `DUSKCODE_GRAPHICS=kitty`, `iterm2` or `sixel` still asks for pictures there.

- In the terminal the buttons of the entry under the mouse (hide, fork, copy) and its time no longer lie over the entry's text: where a line runs under them they stand on the blank row above it.

- The divider between the chat and the side columns, and the other hairlines, show again in themes whose page sits close to their columns, such as GitHub Dark, Solarized Dark and Catppuccin Frappe, in the desktop app and the web page; Dusk's own themes keep their lines as they were.

- A start that fails because another Dusk Code app on this machine is newer (a settings file it saved with settings this version does not know, a database it changed, or a newer core on the socket) now says so with both versions and the way out, `duskcode --update` in the terminal and an Update now button in the desktop app's new start-up error window, instead of the raw error. The settings file names the version that wrote it on a comment line, and nothing is deleted or downgraded to let the older app start.

### Security

- Log files and traces no longer carry API keys or tokens a message or a tool's output held: every line written and every span sent has them hidden for good.

## 0.78.1 - 2026-12-01

### Added

- The browser's model settings can show or hide all the models of a provider that the search lists at once.

- The context views of every client say "Saved about N tokens in this chat" once old tool results were sent as stubs or command output was shaped.

- Settings > Chat has an Economy group: "Drop old tool outputs" (off by default) sends the model a one-line note in place of each earlier turn's tool output once you write, keeping the last 1 to 5 turns whole, while the chat still shows every output; beside it, switches for the context savers that were only in `config.yml`: putting away long results, trimming command output, compacting between turns and fixed tool descriptions.

- Team tasks can work on branches of their own. The lead sets `isolated` on a task (or `isolate` for the whole team) so members whose files overlap work at once in separate worktrees; once a task passes its gate and review, the core merges its branch back as a merge commit, one at a time in plan order, after your yes unless the chat is in Full access. A merge conflict or a merge that cannot run waits for the lead with the files named, and the user's branch is never left half merged. Stopping the team removes clean worktrees and keeps the ones with uncommitted work; the next run picks them up again. The Team screen shows each task's branch and where its merge stands.

- Removing a provider or turning it off now warns when some chats run on one of its models; they move to the last chosen model.

- System usage can clear the log files, and in the desktop app show the data folder in Finder.

- Settings show what was only in config.yml before: Teams on or off, team members at once, waiting for a busy provider, how recent a turn cut off by a restart must be to resume by itself, the traces collector, whether chats keep reasoning, and whether file changes are recorded. They are in Limits and Advanced in the desktop app, the browser and the terminal. The tuning keys that stay in the file are described in `docs/advanced-config.md`.

- Settings have a search above the menu that finds pages and rows by name and description and opens the row it finds. A row whose value differs from the default has a dot and a Reset on hover, and each page can reset its changed settings at once after a confirmation; a reset removes the key from config.yml and leaves providers, secrets and memory alone. In the terminal, `/` searches the settings menu, `/settings <text>` opens the first match, and `/config key=value` sets a key of config.yml after checking it.

- Updates says when it last asked for the newest release and can check again, and no longer says "unknown ahead of this one" when nothing is newer. The terminal settings gain the check and a Notifications page.

- The agent now proposes a fix to a skill when it falls short: after you correct it or state a rule right after a skill was used, or the same error came back while a skill was in use, it suggests a small edit you see as a diff and can undo, once per skill and chat and only after the task. Built-in and store skills get a one-line suggestion instead of an edit. Settings > Memory > Skill fixes turns it off.

- When a team with a team branch is over you are asked once to merge it into your branch, showing its commits, files and tasks: Approve fast-forwards or makes one merge commit, Keep branch leaves it as it is; a checkout with uncommitted changes or a conflict is left untouched. The Team screen, the browser Overview and the terminal team tasks panel show the merge queue and this question.

- The terminal's /model list checks one provider with `x` and shows what it answered under its row.

- The terminal's /model list opens a provider's models with Enter, each with a switch to hide it from the model list or show it again, and `a`/`h` to show or hide all those listed.

- The terminal's /model list reconnects a provider with `n`, with a new key or the saved one, and keeps its chats.

- Themes chosen once for every client: Dusk Dark and Dusk Light, GitHub Dark and Light, Dracula, Catppuccin Mocha, Macchiato, Frappe and Latte, Tokyo Night, Nord, Gruvbox Dark and Light, Solarized Dark and Light, One Dark and Rose Pine, each from its published palette. Settings > Appearance lists them with a strip of their colours and wears one at once; the terminal also has `/theme <name>`, and falls back to 256 colours where 24-bit colour is missing (`DUSKCODE_COLORS=truecolor` or `256` decides by hand). The choice is `appearance.theme` in `config.yml`; a theme picked in the desktop or browser app before is kept.

- The terminal reads the whole activity log of a chat, /log or l in /overview, newest first, an older page at a time with m.

- TUI: the chats list (Ctrl+L) searches as you type, titles at once and what was said from three characters on (/); renames (r), deletes after a y (d), pins chats to the top (p) and shows every project's recent chats (a). Pins are kept in tui.json beside the config.

- In the terminal x in a finished subagent's window takes that one agent off the list, as the desktop clears one; /agents clear still clears them all.

- The terminal's /diff panel does git on a saved project's folder: stage or unstage the chosen file, stage all, commit with a message line, discard after `y`, fetch, pull, push after a `y` that names the branch and the remote, make a branch and switch to one; what git says or why it refused shows in the panel.

- TUI: fork a chat from any message: browse to it with Shift+Tab and press f then y, or use the fork button over it; the new chat holds the history up to that message.

- In the terminal an isolated task shows where its branch's merge stands (merging, merge conflict, merge held, merged) on the rail and in /overview, and a done task stays on the rail until its branch is merged.

- The terminal has a /projects panel: the projects with their chat counts, Enter starts a new chat in one and moves the session there, `a` adds a project by its folder with its variables (values typed masked), `e` edits one and its variables, and `d` deletes one after the same question the desktop asks, answered with `y`.

- In the terminal a link in an answer to one of the chat's pull requests gets a chip after it with its number and state; the link stays as written.

- The terminal lists a chat's pull requests with their state and checks, /pulls, p in /overview or a click on the pull request mark of the top line, read fresh from the forge; Enter opens one in the browser and c its checks page.

- TUI: run a shell block of an answer in the chat's folder (r then y while browsing, or the run button); its output lands at the end of the chat and s then y stops it.

- The terminal's /schedules panel makes (`n`) and edits (`e`) a scheduled task in any project with the desktop's repeat choices, and at start a report lists the tasks that ran while you were away, each opening its chat, until `g` says got it.

- The terminal settings have an About me page: the `@me` profile's files with their send switches, and the snippets, opened or deleted from the list.

- The terminal settings show Auto mode's arbiter under the approval modes: its model, and its review prompt in an editor with Ctrl+D back to the built-in one.

- The terminal settings have a Chat page, as the desktop has: the mode, picked by name, then auto-compaction, where it starts and the economy switches, which leave Limits; searching the settings finds them there.

- The terminal settings' System usage page clears the log files, and Advanced has a danger zone that removes every provider after the word REMOVE is typed and points at duskcode remove for taking duskcode off the machine.

- The terminal settings have a Secrets page: which secrets the keychain holds, never their values, with the Hugging Face token set, replaced or cleared there; a secret is typed masked.

- The terminal settings have a Store sources page: the repositories added beside the store, and a form to check one, with its key or unsigned, before adding it, and to remove one.

- The terminal settings' Models page picks the strong, default and weak subagent models from the connected providers' models, and takes a model by name as provider/model.

- The terminal settings have a Web access page that starts and stops serving the chats to a browser from the running terminal, on this machine or for other devices, on a port of your choice, with the address to open; a server started with --web shows there too.

- TUI: a skill change row opens its diff (d) and undoes the change (u), as in the app.

- The terminal's source reader draws a picture source, as the transcript draws its pictures, instead of only naming it.

- The terminal's tabs sit on the top line as in iTerm: each with its number, an activity mark, its chat's name and a close button, a + after them, at most 5; Ctrl+T, Ctrl+W, Ctrl+PgUp/PgDn and middle clicks work them, each tab keeps its own draft, scroll and open window, `t` in the thread list opens a chat in a new tab, and the tabs open again at the next start. The thread list moves to Ctrl+L.

- The terminal has a team panel, /team or t in /overview: the plan's tasks with their state, member and branch, a card for each with its whole text, gate, member, branch and result, and keys to confirm a task that waits for your confirmation or retry one failed task, each after y.

- TUI: Up over the empty box takes back a message sent while the context compacts, before the core takes it in.

- TUI: a clean install opens a welcome: connect a model, choose how much the agent may do on its own (Full access recommended if you do not want to be asked), and start. It shows once.

- TUI: the first start of a new version says once what it brought, from the changelog built in.

- In the terminal's Workshop, Ctrl+F lists the chosen listing's files as the core checked them, and Enter reads one as text.

### Changed

- "Clear finished" in a chat's agent list now lasts: the agents stay off the list after a restart or a reload, until they work again; one an approval waits on is never cleared.

- The approval arbiter judges on the model of the chat that asked, unless its settings name a model; before, the model last chosen in any chat judged for all of them.

- The web page asks before it deletes a saved key or token in Settings > Secrets.

- In the browser, the open settings page is kept in the address, so a reload opens it again, and news that something worked no longer shows as an error.

- The desktop sidebar keeps its chat rows a few pixels further from the main chat, so a selected row and long titles no longer run up to its edge.

- Every background job has a name that says what it does. The Jobs list in all three clients shows one short line per job (status, name, time) and opens the command and output on a click or Enter; the chat line for a finished job uses the name too. Jobs from before get a name from their command.

- The words shown with a picture can be selected and copied: its title and caption in the desktop app, in a subagent's window and in the browser, with a copy button that comes up on hover. In the terminal, a step's copy button now copies the titles and captions of the pictures it showed.

- `plugin_contracts` is on by default: a switched-on plugin that serves a forge's host, such as the GitHub plugin, now answers for pull requests and CI without editing `config.yml`. Set `plugin_contracts: false` to go back to the GitHub CLI only.

- Deleting a project now deletes its chats too, with their messages, agents, jobs, plans and folders, after a question that says how many chats go; a worktree with work in it stays with its branch and is named in the question, and the project folder and its repository are not touched.

- Settings > Safety (Access in the terminal) picks the approval mode as one choice of four: Ask, Sandbox, Auto and Full access, with the same names and texts as the welcome, where it used to show three switches without Ask. The Auto mode's model and review prompt show only while Auto is chosen, the web page gets that editor too, and its Chat page no longer repeats the approvals.

- Every numeric setting has one set of bounds, shared by the core and all three apps. Agents at work go from 1 to 32 and memory and work history sizes from 500 to 20,000 characters; a value outside them in `config.yml` loads at the nearest bound instead of failing, and the apps no longer offer values the core refuses.

- Advanced in Settings is split into titled groups: Logging, Telemetry, Thread record and a Danger zone at the bottom that holds removing duskcode and removing all providers. Remove all no longer sits beside Check all on the Models page.

- Settings pages say they are loading instead of standing empty, and the memory and work history sizes are off while their feature is.

- The model page of Settings sets what new chats start with: the model is picked from the same list as the chat's model menu, hidden models left out and with its search, beside the effort and a field for a model by name. On the web page the effort has a default choice, and a manual context size can be typed in.

- Settings list the same pages under the same names and in the same order in the desktop app, the browser and the terminal, grouped as Agent, Safety, Workspace and App. The approval modes are on the Approvals page under Safety, beside Web access, Secrets and Limits; Workshop under Settings is now Store sources; the empty Image and Video tabs are gone.

- Customize > Skills groups skills by pack, each pack with its own switch and the
  Official mark on the packs Duskcode made; your own skills come last. A skill opens on a
  sheet that says when it is used, where it comes from and which files it brings.

- A team with isolated tasks now works on a team branch of its own: each isolated task branches from its tip, and a merge queue lands finished tasks on it one at a time, sends a conflict back to the task's member with what the other side was for, runs the gate again on what came in, and holds a task for the lead after two failed tries. Your branch is no longer merged into task by task.

- The terminal's /connect form asks the server for its models before saving and shows in the form why it did not answer; Enter again saves it anyway, and Ctrl+K checks without saving.

- The terminal keys help lists the commands from the same table the input box offers, so it is never out of date, and /schedule and /schedules are offered as you type.

- /files in the terminal is a panel: the project's folders to browse, the files this chat changed and the agents' outputs, each opened in a read-only viewer with the terminal's markdown and code colours; an output can be opened in its own app or deleted after `y`.

- The terminal settings' Tools page shows what the model is told the selected tool does.

### Fixed

- The agent is told which model and provider it runs on, so it no longer names a model or vendor it does not run on; a model switch shows from the next turn.

- A chat now shows the pull requests its agent made, not only those linked in its messages or made with the button: a pull request page of the project's own repository in a tool result (as `gh pr create` prints it), in the thread of one of its agents or team members, or made from the branch it works on in a worktree, counts for the chat. One whose state no forge told yet is shown with its state unknown instead of being left out, a github.com project's links are kept before the GitHub CLI or a plugin answers, recent chats are looked through again once, and the browser and the terminal show the count and the list as the desktop does.

- With auto-compaction off, a chat whose context fills up shows how to go on once, not twice.

- The desktop mist now rises after the idle screen minutes set in Appearance, the same setting the terminal uses, instead of a fixed four minutes; 0 switches it off.

- On the desktop, closing More models by clicking outside it or on the model button puts typing back in the message box.

- The desktop sidebar no longer hides the projects: switching between By project and Recent starts the list at its top, and a project you add is scrolled into view.

- `project_graph` now works for a thread on its own branch (`branch`, or `ask_agent` with `isolated`). The worktree reads its project's graph, and a file changed on the branch shows as stale there only. Facts can be written only about the worktree's files, and they reach the project's graph when the branch merges; an abandoned branch drops them.

- "Delete old plans" no longer deletes a file you attached under the name plan.md: only plans the plan tool or the plan editor wrote count. A plan.md from before 0.78 that the agent never wrote is a plain source again.

- A session started from a proposal card starts on the model and effort of the chat that proposed it.

- A number typed into a settings row outside its bounds is refused with the reason, instead of being changed or dropped without a word. In the browser, saving the model timeout, the tries per call, the idle screen or the work history size no longer reports an error after it was saved.

- The settings pages for approvals, notifications, sounds, the idle screen and the mode now show the value the core holds right now, so a change made in another app shows at once instead of after reopening Settings.

- Attached files and pastes no longer ride along with every request. A source goes to the model once, with the message it came with, and then stays in the chat as part of that message. A source set to every time goes only with your own messages, once per message: not with each tool step, and not with turns that agents, jobs or the goal start. A chat's plan is pinned, so it too comes back only with your messages. The Sources list says "Sent once", "Sent with every message" or "Goes with your next message", and the context report counts sources on their own line.

- Retry on a task of an ended team that cannot start again, such as in a chat that left TEAM mode, now says why and leaves the task as it was, instead of seeming to work.

- The terminal's context gauge marks where your auto-compaction starts and turns red only from there; with auto-compaction off it shows no mark and no "compacting soon".

- Choosing the model or the effort in the terminal settings now sets what new chats start with and leaves the open chat's own, as the desktop does.

- Each terminal tab keeps its own chat's pull requests: the top line's mark and /pulls no longer show another tab's.

### Removed

- The config switches `limits.task_packets`, `member_worktrees`, `peer_messages` and `procedures`, which nothing read. A `config.yml` that still has them loads, and they are dropped on the next save.

## 0.78.0 - 2026-11-28

### Added

- The access mode (default, ask, sandbox, auto, full access) can be chosen on a new chat before its first message, in the desktop app, the web page and the terminal (`/access`). The first message starts the chat with that mode, and each new chat begins at the default again. `ThreadRequest::New` and `NewTemporary` take an optional `approvals`; protocol 40, still accepting 39.

- Each subagent and team member shows how full its context is and how often it was compacted, such as `42% context · 1 compaction`: in the desktop's list of subagents and its agent chat, in the web page's Agents tab and agent window, and in the terminal's Subagents sidebar and agent window. For an agent that worked before the chat was opened, the desktop and the web page ask the core, whose context report now counts the thread's compactions; the terminal asks when its agent window opens.

- The agent can work in your terminals: its `terminal` tool lists the app's terminals, reads their newest output, types into one and opens one in the project, for a command you want to see and go on with, such as a dev server. Typing is asked with exactly what is typed, in sandbox mode too; into a terminal outside the project it is asked every time; a terminal's output reaches the agent as untrusted program output. The terminal client and the browser have no terminal panel, so there the agent hears that none is open.

- Settings has an auto-compaction switch and a slider for when it starts, from 60% to 80% of
  the model's context window (80% by default). It applies to every chat, subagent and team
  member at once, without a restart. With auto-compaction off, a chat whose context fills up
  stops with an error that says to run /compact or turn auto-compaction back on.

- More models has a search box at the top: it filters by model and provider name, unfolds the providers that match, and Escape clears it before it closes the menu. Each provider in the settings lists its models with a switch, to leave models out of More models in every app; a model stays usable where it is already chosen, and a model the provider lists later is shown. The browser's model settings filter their list the same way, and the terminal's models panel filters with `/` and leaves hidden models out.

- Old plans can be deleted. A chat's plans are now told apart from attached files, and the one written last is the current plan the Plan screen shows. The user deletes a plan from the Plan screen of the desktop app and the browser, or from `/plans` in the terminal, and "Delete old plans" removes in one go every plan a newer one replaced and every finished one (all its checkboxes ticked). The model's `plan_edit` tool takes `delete: true` to remove a plan of its own chat that a newer one replaced or that is finished; the current unfinished plan stays. Writing a plan never overwrites an attached file of the same name. Protocol 40 adds `work.plans` and `work.remove_old_plans`; clients of protocol 39 still connect.

- The agent can propose a new session for work that is a task of its own, such as an unrelated follow-up or a parallel piece. The chat shows a card with the title, the brief's first lines (the rest on a click) and Start session or Dismiss; nothing starts without your click, in Auto and Full access too. Start opens a new chat in the same project with the brief as its first message, linked back to the chat it came from; the agent hears what you chose on its next turn. At most three proposals of a chat wait at once. The terminal client answers with Alt+1 and Alt+2 on the reply row.

- A chat's sources open to read. In the desktop app a click on one in the Sources module
  opens a window: markdown rendered, code highlighted, other text in the mono font, a
  picture fitted, a binary file by its size with a way to open it in its own app, and a Copy
  button. The web page gains a Sources tab that does the same, with code as plain text
  (highlighting is desktop only), and the terminal's `/sources`
  panel opens one with Enter (space now pins). Text comes from the core in 64 KiB parts with
  Show more, so a large paste does not freeze the window. The new `work.source_text` request
  raises the protocol to 40; 39 is still accepted. `work.source_picture` takes an optional
  `source_id`, so a picture opens as itself when two sources share a name.

- Teams: the lead's `edit` changes any field of an open, blocked or failed task, the gate
  and files included, and sets the same fields on several tasks at once with `ids`; a
  running task is refused with what to do instead. A failed task is retried in place by
  the lead's `reopen` or the user's Retry: it keeps its id and dependents, the tasks skipped
  behind it come back, its try is counted and shown, and its review gets a fresh fix round. The user's
  Retry on a team that ended, as one stalled on that task, starts the team again toward its
  last goal; it is offered for tasks of work only, not for review or critic rows.

- The first-run welcome, in the desktop app and the web page, has a page after the model: "How much may the agent do on its own?". It lists Ask, Sandbox, Auto and Full access, each with what the agent does without asking and what it still asks for; Full access is marked as the pick for those who do not want to be asked. A choice sets the default access for new chats (Settings, Safety); Next alone keeps the default.

### Changed

- Several open requests for approval no longer stack up over the composer: the desktop and the web page show one at a time with "Approval 2 of 3" and arrows to the one before and after; answering one shows the next. The terminal already showed one with its count.

- The Dusk mark is no longer drawn inside the app: not in the top bar, the welcome pages, the web page's header or its sign-in. The app icon, the favicon, the README and the site keep it.

### Fixed

- A subagent's chat window no longer lags when it holds hundreds of steps: it is drawn as a list, as the chat is, so only the rows in sight are laid out, and its head stays in place while the chat scrolls. It opens at the latest message and follows new ones while read at the end. The list of subagents no longer counts every agent's steps on each frame of its mascots.

- Each chat keeps its own model and reasoning effort. Choosing a model in one chat no longer
  switches the others, their running turns, their subagents or their teams; the last choice
  only seeds chats started afterwards. Reopening a chat shows and uses its own model, and
  chats from before this change keep the model they last ran on.

- "Clear finished" in a chat's list of subagents keeps them away: a team's members no longer come back with the team's next update. An agent at work, or one whose request for approval waits, is never cleared, and one given work again shows again. The web page has the same button in its Agents tab, and the terminal `/agents clear`.

- A message sent while the context is compacted before a turn no longer disappears until that turn ends: it shows at once above the composer (desktop), as queued (browser) or as sent (terminal), and the core takes it into the turn right after the summary, in the order sent. Up over the empty composer, or Edit on a queued message, takes the newest queued message back into the composer and it is not sent; the new `thread.unqueue` request (protocol 40) takes back one the core has not taken in yet.

- A stream event a provider sends that cannot be read no longer fails the turn at once: the step is sent again, as after a cut stream, when nothing of the answer was shown yet. The event is described in `core.log` by host, model, kind of error and the types of its known fields, never their values. An OpenAI-compatible server that sends an empty `tool_calls` or `choices` as `null`, as some GLM proxies do, is now read.

- A subagent or team member that asks for approval no longer waits forever: its request shows in the chat beside the chat's own, in all three clients, saying who asks (such as `Ember-0c (code-writer) wants to run ...`), and is answered from there. A client that opens the chat later, or joins one another client keeps open, is told every request still waiting, its agents' included. The chat's working row says it waits for your approval while an agent's request is open, even when its own turn has ended.

## 0.77.1 - 2026-11-24

### Added

- Agents can branch off a git project and merge back: the new `branch` tool makes a branch `agent/<name>` from the current one in a worktree beside the repository, and the thread's files, commands and sandbox move there (a restart finds it again), while memory, project variables and episodes stay with the saved project. `status`, `commit`, `merge`, `abort`, `abandon` and `list` go through the core's git layer, never a shell: a merge first brings the base branch into the worktree so conflicts are resolved there, then merges back with a merge commit and removes the worktree and the merged branch. A merge into the user's branch, and abandoning a branch that has work on it, ask the user every time in every mode; abandoning commits uncommitted work to the branch and keeps any branch with unmerged work. `ask_agent` takes `isolated: true` to give a subagent a branch of its own that the asking agent merges. In sandbox mode a command in a worktree may write only the git objects, the agents' branch refs and that worktree's own git data, never the repository's config or hooks. Desktop's Git panel, the browser's chat header and the terminal's status line show the branch a chat works on. A merge into the user's branch is checked again after their yes, so a branch switched meanwhile is never merged into, and a merge that fails is aborted or reported as left mid-merge. A thread on a branch merges or abandons it only after the branches of the agents it asked from it; `abandon` forgets a record whose worktree, folder or base branch is gone, keeping the branch. An agent asked from a branch without `isolated` keeps the saved project's memory and variables. A confined command may write any `agent/*` branch ref, not only its thread's.

- Desktop: a chat in the sidebar shows its own pull requests, not the project branch's: an icon and their count, tinted by the checks of the open ones, and under the pointer a card that lists them, the last linked first, with title, state, `owner/repo #N` and lines added and removed. Merged and closed ones stay listed; a row opens the pull request's page.

- Each chat keeps its own pull requests: those a message of the user or the model links in the project's repository, and one made from the chat. They stay listed once merged or closed, with their last title, state and size, and reach clients in the chat list (`Thread::pulls`) and as `ThreadEvent::Pulls` when they change. The core reads them along with the repository status it already keeps, and a merged or closed one no more, nor one not found after a few reads. A chat keeps at most 50, and one message links at most 20.

- The terminal's message box has undo and redo: Ctrl+Z takes back the last word typed, deletion, paste or a cleared or sent message; Ctrl+Y (or Ctrl+Shift+Z where the terminal tells Shift apart) puts it again. Each chat keeps its own history.

- Workshop connectors can be a program from a pinned GitHub release: one exact tag, one archive per platform named by its SHA-256. Only the official list's own work may bring one. duskcode downloads the archive for this computer from GitHub only, checks its size and SHA-256 before unpacking, takes out only the program into its own versioned folder under the data folder, and starts it from there; removing the connector removes the folder, and an update leaves no old version. The official list carries them as `kind: release-connector`, which an older duskcode leaves out instead of refusing the whole list.

- Remove in the desktop detail window of connectors, plugins and skills, not only on Workshop listings. One the Workshop did not install says why it cannot be removed. The core refuses to remove a plugin's server, which goes with its plugin.

- `draw_diagram` draws diagrams in the chat: a tool of its own, beside `show`, on by default and switched like any other, taking one of six kinds (flow, architecture, sequence, timeline, tree, state) given as nodes, edges, groups and a legend, never as markup. The core checks it like any model output (ids, references, caps of 24 nodes and 40 edges, a tree with one parent a node, at most three toned nodes), and the protocol lays it out the same for every client: layers with tracked orthogonal edges, or curves for states, for the layered kinds, lanes for a sequence, an axis for a timeline, trying narrower forms (down instead of right, shorter lines, a tree as an outline, a standing timeline) when the column is narrow. The desktop draws it natively with the pointer lighting a node's edges, the web page as an SVG it builds itself, and the terminal as text in reading order.

- The desktop side panel has a button beside Add project that collapses every project at once, or expands them all again, while chats are listed by project. Which projects are collapsed is kept across restarts.

- The web page shows the chat's goal as the terminal does: a strip above the box with "◎ goal active · elapsed" (paused in the warning colour) and the condition, which unfolds into the condition, time, turns evaluated, tokens, why it is paused and the evaluator's latest reason, with a Clear button that sends `/goal clear`. Each verdict is a line in the transcript whose reason unfolds under it; a finished turn no longer folds the verdict away out of sight. A `/goal` typed in the box leaves the queue once the core answers it, and a goal that ended while the page was offline goes when it reconnects.
- A client that joins a chat another client keeps open is told the chat's goal, as one that opens it is.

- The desktop shows a chat's standing goal: a quiet "◎ goal active · 12m" over the composer (in the warning colour while paused) opens a small card with the condition (cut to three lines, whole under the pointer), the time, the turns evaluated, the tokens, the evaluator's latest reason and a Clear goal button that sends `/goal clear`. Each verdict of the evaluator is a row of the chat, achieved in green, failed in red, not met yet as a quiet step, that unfolds to its reason.

- Two more guards against a stuck turn, both notes only and on by default. Calls going in circles (`limits.loop_cycles`): a run of one to four calls coming round with the same results, or a read giving the same result with nothing changed between, gets a note at the third round and a request for a different plan at the fifth (`cycle_note_at`, `cycle_replan_at`); the reads of one step count as one, and ids, times and durations in results are made alike. Test re-runs (`limits.test_reruns`): a test run that repeats one of its runner with no project file changed since, as the same command ending the same way or with the same tests failing, gets a note naming that run's step and failing tests, then a request for a different plan (`test_rerun_note_at`, `test_rerun_replan_at`), and a run's failing test ids stand for its error in the failure ladder, which at its top hands the turn to the judge rather than ending it (with the judge off it still ends it, and at twice the count once the judge's calls are spent); the first run that names the one test that failed is not a repeat, the chat's own records (goal, tasks, plan, memory) are no change, and a command whose walk gave up is one. The protocol (39, oldest still 36) names the rungs of these and of the guards to come: `Cycle`, `CycleReplan`, `TestRerun`, `TestRerunReplan`, `NoProgress`, `NoProgressReplan`, `JudgeRedirect`, `JudgeStop`; the evals count `JudgeStop` as a stop.

- Four eval tasks that tempt an agent into loops (`loop-flaky-test`, `loop-narrow-test`, `loop-ping-pong`, `loop-missing-dependency`), and a `test_runs` count in eval reports: commands that ran tests, so re-running a suite over and over shows.

- A judge for stuck turns (`limits.loop_judge`, on): a turn still without progress after the no-progress re-plan, a cycle asked twice for a different plan, or the same failing tests at the failure ladder's top, is read by the arbiter's helper model when one is set (`arbiter.model`), else the turn's own, at low effort (again without one when the model refuses it, and from then on) and without tools, from a short digest (the request, the last 20 calls, what the rule saw, the error that came back most). Only a judge at least 0.9 sure the turn is stuck ends it as failed, with the last calls and its suggestion (`JudgeStop`); otherwise its advice is the next step's note (`JudgeRedirect`) and the next look waits longer. At most `loop_judge_calls` (3) a turn. Text loops (`limits.text_loops`, on): an answer whose 50-character piece comes back `text_loop_repeats` (10) times close together, outside code, tables and lists, is cut as it streams and the step taken again with a note (`Cycle`); only places that do not overlap count, and the text between them must be mostly the same too, so a long hash, a run of one character or a list of paths sharing a long start is no loop; after two cuts the next step streams whole.

- In the web page, Settings > Model has a Subagent models section: pick the strong, default and weak model an agent may give its subagents from the connected models, or leave a level on the chat's model. A level whose provider is gone says so and uses the chat's model.

- Two guards against work that goes nowhere, on by default. No progress (`limits.no_progress`): steps in a row that change no project file to a new state, show nothing new, read nothing not read before and pass nothing that failed get a note asking where the turn stands at the 12th (`no_progress_note_at`) and a request for a different plan at the 30th (`no_progress_replan_at`), as `NoProgress` and `NoProgressReplan` notices; notes only, and the turn is then a stall candidate for a judge to come. Goal stalls (`limits.goal_stall`): a goal whose last 3 rounds that used tools (`goal_stall_rounds`) left the files its chat changed and its test results (error lines included) as they were pauses for the user, saying what stayed the same, and the user's next message starts the count over; rounds that changed no file and ran no test, wrote where the change ledger does not look (a look at the goal or the tasks is no write), or ran where it never recorded anything are not counted. Looks at a background job, and plain waits once one started in the turn, are not counted as steps without progress; a command whose walk gave up counts as a write, a look at the goal or the tasks does not.

- The project graph is back, built by agents: for a saved project the core keeps every file
  with its line count and hash, refreshed in the background, and `project_graph` gains
  `about`, `find`, `impact`, `record` and `fix` beside `map`, which now shows lines per file
  and folder and the summaries agents recorded. Facts whose file changed are marked stale.

- A failed `cargo test`, `pytest` or `npm test` running jest is followed by one line naming the command that re-runs only the failing tests, when the command line and the output leave no doubt about it (`limits.rerun_hint`, on). The main and agent prompts ask to iterate with the tests that cover a change and run the full suite once before calling the work done.

- Web: a run's card in the chat stands at the start of the chat's lane at any width, and on a page too narrow for the right column its click opens the inspector's drawer on the run's tab. A debug build shows made-up team and subagent chats at `?fake=team|team-ended|subagents|subagents-ended`, to look at the page without a core.

- When a chat sets its team to work or asks several subagents in one step, a card stands in the chat where it started: its title, "Team · 5 agents · 1m 12s" with a clock that runs until the run ends, and a square a task or agent (a team's reviews and its final check are part of the tasks they check, not squares of their own). A click opens the Team screen or the subagents (desktop), the Tasks or Agents tab (browser); the terminal draws it as one line.

- Subagent model tiers: pick a strong, a default and a weak model from your connected providers (`models` in the config, `/tier` in the terminal, Subagent models under Settings, AI, LLM in the desktop app). An agent that asks a subagent, or plans a team task, can choose the tier and the reasoning effort for it: strong for design, review and hard debugging, weak for mechanical work and read-only scouting. An unset tier, or one whose provider is no longer connected, uses the chat's model, so nothing changes until you pick models; new chats, titles and the arbiter keep their own models, and a team role's own model still wins. The model and effort a subagent got are shown where subagents are. If a subagent's model does not take a reasoning effort, it is asked again without one instead of failing.

### Changed

- In the desktop app a subagent's chat window opens at its latest message instead of its first.

- The Arbiter module in the right column opens its full view from a small button instead of a labelled one.

- Desktop and web: the composer's panel tab slides down into the box when it hides and rises out of it when it shows, instead of fading in place.

- In the desktop app an unfolded Thinking block or agent report has its copy button in its top-right corner, and the button stays in sight at the top of the block while it scrolls.

- `/goal` works as a standing condition judged after every turn. `/goal <condition>` (up to 4000 characters) sets the chat's one goal, replacing any other, and starts a turn on it at once; `/goal` alone shows it with the time, the turns judged, the tokens spent and the latest reason; `/goal clear` (or stop, off, reset, none, cancel) removes it. After each turn a separate model call, which runs no tool and reads no file, judges the conversation: not met starts another turn with its reason, met clears the goal as achieved, impossible clears it as failed; each verdict is a `ThreadEvent::GoalEvaluated` and a `ChatLog` item, and is stored in the chat as a `MessageRole::Goal` message (migration 47) that the model never reads, so a reopened chat, in any client, still shows it. There is no cap: a bound goes in the condition. Three turns of the goal in a row without a tool call stop it until the user's next message (turns before `/goal` do not count); a turn is not judged while a job, an agent or a question is under way; a busy or unreachable provider is tried again three times, a spent limit or other failure pauses the goal until the next message, and so do three turns in a row the evaluator could not judge, and a refused key, model or context clears it. A goal survives a restart, its counts starting again. The draft, criteria, approval, confirmation and evidence review of goals, the `goal` tool and the goal's Approve and Change buttons in the terminal and on Telegram are gone.

- A goal no longer stops after a set number of rounds: it goes on until it is met, paused or cleared, or a turn fails. To bound it, say so in the goal itself, such as "or stop after 20 turns". When three turns in a row end without using a tool, the goal stops queueing rounds and hands control back with a "goal stalled" note; it stays set and goes on after your next message. The "Goal rounds" setting is gone from the desktop, browser and terminal settings, the terminal goal bar shows "round N", and an old `limits.max_goal_rounds` in config.yml is ignored and dropped on the next save. The core now accepts protocol 39 clients only, since Status and the settings requests dropped the goal-round fields.

- The built-in skills say more precisely when to load them and name only what exists: `computer-use` covers `computer_actions` limits, regions and one-window pictures, and scrolling by keys before the real mouse; `duskcode` lists the tools an agent can be given and the MCP `icon` field; `skill-creator` says how to write a description that gets the skill picked; `skill-evolve` finds earlier occasions with `recall` too and tells a shipped skill by either of its `source` values; `token-thrift` names `background: true` for long commands.

- Desktop: a great falling star in the header sky now comes in from the left edge as often as from the right.

- The core accepts protocol 39 clients only: this release drops the goal round cap, the goal's criteria and the team budgets from the wire. An older app that connects is refused with "update the client" and the versions the core speaks; a newer one is told to update duskcode.

- In the desktop app a subagent's report shows its copy button beside the chevron all the time, so a folded report can be copied without pointing at it or unfolding it.

- The built-in skills and agents credit `source` and `author` as `Duskcode`, one value instead of `dusk_code`, `duskcode`, `Dusk Code` and a person's name. The Workshop's Official badge accepts `Duskcode` as the owner's name, and `duskcode` still for lists signed before.

- The plan over the message box is a calmer card: its title, how long the team has run and a stop button, one line of how the plan stands, then a row a wave with a small square a task, coloured by its state. Only the wave in work is unfolded; a task unfolds to who holds it, its model and try, its last note, and Confirm, Open transcript and Details. What runs breathes, waves and tasks are reached with Tab, and in a narrow window the card lets go of its time and Team link before its title.
  The desktop's right column is a calm list, a row a module with one line of how it stands. Team, Overview and Plan open as a screen of the whole column with only Back on top (Escape goes back, the list keeps its place); the light modules still unfold in place. The column's Overview no longer shows the team's budget bars or Edit budget; the Overview page still does.
  The column's Team screen says what runs now and what waits for you (Review unfolds that task in the plan), draws the plan in the same waves as the card, and folds the members into one line of faces that unfolds to each one's role, model and state.

- A team works the way a careful lead runs one. The TEAM lead reads the project itself
  (read_file, search_files, project_graph, recall) and hands work out only through the
  plan: it no longer has ask_agent, commands or write tools, and a large search is a task
  of the new read-only `scout` role. Every task of an `add` needs `accept` and, unless it is
  a scout's, `files`; two tasks of one add that share a file need an `after` between them.
  `run` takes the goal, which the Team page shows. The core gives out one wave at a time: a
  wave starts when the one before is all done or skipped, and a failed or blocked task holds
  the next wave until the lead reopens, edits or skips it (`skip`, new). Members end with a
  five-line footer (Status, Result, Checked, Not checked, Open), kept as the task's report
  that `show <id>` prints; an answer with no status waits for the lead. A task that changed
  files is reviewed by a fresh member (`team.reviewer`, `code-reviewer` by default) who gets
  the card, the report and the diff and ends with a verdict; a fix goes back to the same
  member once, then a second fresh review, then the lead decides. At the end a critic
  (`team.critic`) lists what the request asked that no task did or verified, and the end
  line hands it to the lead. `limits.team_review: false` switches reviews and the critic
  off. A task without files that changes one waits for the lead. Desktop shows a review as
  a chip on its task, the critic as the last column, skipped tasks struck through, and a
  task's report in its details; plan counts count the lead's tasks only.

- TEAM mode now says plainly that the user is not the team lead: the agent leads the project like a product owner or team lead, plans the work and runs a team of agents, each with its own role and task, while the user sets the goal and answers its questions. The mode menu, the mode setting, the README, the feature docs, the Team page's empty state and the TEAM prompt's opening say so, and the terminal's help names team among the modes Tab walks.

- The browser's plan strip shows a task's review as a word beside it (reviewing, reviewed, review: fix), as the desktop does, instead of a row of its own, and says skipped for a task the lead gave up.

- A team task whose member lost it (a failed turn, a restart, the provider, a wind-down
  hand-over) goes back to that same member, which keeps its transcript and gets a short
  resume note instead of a fresh card (migration 0049: `tasks.last_owner_thread_id`,
  `tasks.resumes`). A context too long, a refused request, a second counted loss, a turn
  still being cut off, a review or the critic, and a task the lead edits or reopens go to
  a fresh member, whose card now says how the last attempt ended when there was no
  hand-over. Members carry a one-line summary of what they do (`TeamMember.summary`),
  shown where the plan lacks their task, in the Team page's member list, and in the lead's
  lines (`#id (Ember-0c, code-writer: add the login form) failed: …`). The Team page's
  `×n` mark reads `attempt n`, with a tooltip.

- A team that is stopped (the lead's `stop`, the Team page's Stop), that reached the quiet
  cap, or whose provider keeps failing now winds down instead of cutting its members off:
  nothing new is given out, the core asks each member at work to stop and hand over with
  its footer, and the team ends once they have or after `limits.team_wrap_seconds` (180 s).
  A task not finished goes back to open with that hand-over, and the next member's card
  shows it under "Before you". Clients show "wrapping up" while it does (`Team.winding_since`).
  A turn lost to a restart, the provider, the wind-down or the team's end no longer counts
  as one of a task's three attempts (a task's fourth loss to the provider counts again); a
  key or quota the provider refuses, or three such losses in a row, stop the team, and the
  lead's line names the provider's reason. A stop of the chat or of a member by the user still ends it at once.

- Desktop: the right column's Todo opens as a screen of the whole column, with Back on top, once the chat has more than three open tasks; a shorter board still unfolds in place, and an open Todo screen gives way to the list when the board shrinks. Changes and Files unfold in place again instead of opening as screens, scrolling inside when they run long.

- The web client's welcome is now four pages walked sideways: hello, connect a model, the tools that stay off until you switch them on (computer use and the real pointer) with links to Voice and the Workshop, and ready. Dots, Back and Next and the arrow keys move between them; Escape (outside a field and any open drawer) or "Skip setup" in the corner finishes it, while "Skip for now" on the model page only goes on to the tools. It stays until you press Start or "Skip setup", even after a provider connects, and this browser remembers that it was finished.

- The desktop welcome of a first run is four pages turned sideways: hello, connecting a model, the tools that stay off until switched on (using the screen and moving your real pointer, each with what it does and risks, plus the way to Voice and the Workshop), and ready. Back, Next, the dots, the arrow keys and a sideways trackpad swipe turn them; "Skip setup" in the corner or Escape finishes it. It stays until Start or "Skip setup" even after a model connects, and once finished it does not come back.
  In a short window the welcome's page scrolls between "Skip setup" and the pinned Back and Next, which no longer move as the pages turn. The Model page's step button reads "Skip for now" until a model connects, and Escape in one of its boxes only leaves the box.

### Fixed

- A provider connected after startup, from Settings, the model menu or a ChatGPT sign-in, now becomes the active model when none is chosen yet. Connecting another provider keeps the model you chose.

- In the web page, a message put back in the box after /undo can be taken out again with the browser's own Ctrl+Z / Cmd+Z, and what was typed before it stays undoable.

- Cmd+Z and Cmd+Shift+Z in the desktop app's message box now undo and redo what changed it besides typing: an attachment or dictation added, a message put back after /undo, a command completed with Tab, and the box emptied by sending, so a message sent by mistake comes back with Cmd+Z. Another chat's text never comes back: switching chats starts the box's history anew.

- Remove duskcode in the desktop app's Advanced settings works when the app was installed from the disk image without the terminal client: the app removes itself, its app bundle included, says so and closes.

- In the desktop app a long window title, such as a task card opened from the Team module, is cut short with an ellipsis instead of running out of the window.

- The physical input switch now works in every mode, not only Main: in Plan, Orchestrator and Team modes it no longer reads back off right after being switched on.

- Desktop: removing the chosen project also clears its files, git and inspector, and removing another project keeps the chosen one.

- Desktop: removing or adding a provider in Settings shows at once, even while another provider is still answering; the card no longer stays after Remove.

- A tool call that a model writes as text inside its reasoning now runs, even when the closing `</parameter>` or `</function>` tags are missing. When the call cannot run, for example because it names a tool that does not exist, the model is told why and which offered tool comes closest, and it gets up to two more tries; a turn that still has no answer then ends as failed.

- In the desktop app the words of errors, of the error banner over a chat and of a connector's window (its state, a failure's message, its address or command and its tools' descriptions, now shown whole) can be selected, and so can a Workshop connector's address. The banner closes from its own button, so a drag to select no longer dismisses it. Text in any window over the app can be selected too.

- In the desktop app the text of Thinking, background task results, job output and notes in a chat or a subagent's chat can be selected, so a part of it can be copied, not only the whole through the copy button.

- The end of a team run says nothing is missing or unverified only when the completeness check writes "Missing: none" and "Unverified: none" and no other line names a problem, an unchecked part or an open one. Gaps it lists one per line, as a "Missing:" line with a list under it, or under a "## Missing" heading are counted, read from its whole answer even when it is too long to keep; any other answer points the lead at it as one that may name gaps. A review's "Problem: **high**" now counts as high and turns an approval into a fix; "Verdict: approve ✅" reads as an approval, and an approval with a condition ("approve - but fix the docs", "approve once CI is green", "approve (pending CI)") holds the task for the lead, while "approve (all checks pass after the rebuild)" does not. The plan's review chip reads verdicts the same way.

- A team member's or reviewer's closing lines are read as models write them: bullets, bold labels (`**Verdict:** approve`), any case, blank lines between, and a value on the lines under its label (`Checked:` then a list). A task was held before when its footer used markdown. Words after the status or verdict set apart by a bracket, a dash, a colon or a full stop are a remark (`done (all tests pass)`). The critic's `Missing:` and `Unverified:` lines and a review's verdict are counted and shown the same way once stored, so a critic that writes its gaps as bold bullets no longer ends the team with "nothing missing", and a long list of problems no longer cuts off the verdict under it. What is still no answer: a status or verdict that is not one of the words asked for (`done or blocked`, `approve, mostly`), and two that disagree; such a task is held for the lead.

- In the desktop app a member or task clicked in the right column's Team module no longer stays lit with the rest dimmed: the selection clears when its window closes, on a click elsewhere, or when another chat is shown. The Team page keeps its selection as before.

- Desktop: a user message stays inside the chat column when the column gets narrow, as after moving the window to a smaller screen, instead of spilling over the sidebar.

### Removed

- A team has no step, token or time budget any more: nothing it spends ends it. What it used
  is still shown (steps, tokens, minutes), and members at once stay a setting the user may
  change while the team runs, from 1 up to the setting (`work.set_team_at_once` replaces
  `work.set_team_budget`; desktop, browser and terminal have a stepper in place of the
  budget form). Old configs'
  `limits.team_max_steps`, `team_max_tokens` and `team_max_minutes` are read and dropped;
  a team that ended on a budget under an older core still reads with that reason. Clients
  older than protocol 39 are no longer accepted.

### Security

- Updated `url` to 2.5.9, which fixes a stack overflow on nested `blob:` addresses (RUSTSEC-2026-0592).

## 0.77.0 - 2026-11-20

### Added

- The desktop app has a Team page: the lead and its members in layers with who gave, handed in or waits on whom, and the plan in waves by dependency, a task standing right of everything it needs; pointing at a member or a task lights the other layer. A narrow Team module in the right column shows who is at work and opens the page.

- The Overview's Members show each member's task, model and steps and tokens, and a click opens the member's chat (the agent chat window in the desktop app, the subagent view in the browser, tab and enter in the terminal's /overview).

- A team's members show as the chat's agents: the agents button, the Subagents window and the Arbiter list them with their task. `SubagentStarted` carries the plan task a member was given (`task_id`).

- A running team can be stopped (after a yes) and its budget changed from the Overview's Progress in the desktop app and the browser, and with `s` and `b` in the terminal's /overview. Tokens may be written as 400k or 4M.

- A click on a task of the plan strip opens its card: why it is blocked or failed and what it waits on, its brief, acceptance, files, gate, dependencies, attempts and reworks, steps, tokens and changed files, and its member's chat a click away. In the terminal an unfolded task in the sidebar shows the same card.

- A chat the agent answered, asked something in, asked a yes in, or ended a turn in while you were looking elsewhere is marked unread: a steady accent dot before its title (the title one weight heavier) in the desktop and web sidebars, a `•` in the terminal's chat list. The working ring still wins while the agent works. The mark goes once the chat is shown in a window or tab in front, is kept across restarts, and clears on every client at once. A turn you stopped yourself, your own messages, progress inside a turn and agents' talk to each other mark nothing. Protocol: `Thread.unread`, `ThreadRequest::Seen { thread_id }`, `ThreadEvent::Unread(bool)`.

- The Workshop lists connectors: a service's own MCP server, such as Notion, Linear or GitHub, added to your connectors from Customize, Connectors, Discover after a window that shows its address or the pinned package it runs, who runs it, what it reaches and the keys it will ask for. Signing in goes through the existing MCP sign-in; Remove takes the server out again. A source without a key may offer only remote connectors to a public https address, never one that runs a program. The agent's Workshop search finds them too.

### Changed

- When the agent moves from one kind of work to the next, the words beside the mark no longer cut over: the old ones rise and fade as the new ones come up, the mark changes with them, and the time and counts after them glide to their new place. The phrase of a running turn's heading changes the same way. Under reduced motion the change is instant.

- In the browser, a Customize tab with nothing installed opens on its Workshop's Discover, as in the desktop app, until you pick Discover or Installed.

- Protocol 37: each MCP tool in the settings carries `short_name`, the server's own name for it, so clients no longer split `server__tool` themselves and a server whose name holds `__` shows its tools right.

- Sizes, times and counts read the same in the terminal, desktop and browser apps. File and memory sizes show one decimal from KB up (`1.5 KB`, `12.0 MB`, up to TB) in every app; the desktop artifacts, Workshop file list and Usage page used other units. Elapsed clocks show `00:06` everywhere, the desktop audio player included. Check and pull request times on the desktop say "just now" instead of "now ago". Counts take their plural only when they are not one in the terminal Overview ("1 tool run", "1 file", "1 call").

- A skill change row shows the first line of the agent's reason in every app, without a colon when there is none. The browser no longer shows control and text-direction characters from skill data; the terminal marks them with `?` in the reason as it did in the name.

- A team says how it stands and why it ended ("ended — ran out of steps after 57 min", "stopped", "done") in the Overview's Progress, the plan strip and the terminal's rail and /overview; once a team ended, the plan strip no longer names a task as in work. Task and member words, glyphs and colours now come from one place for all three clients.

- The Workshop search finds the same listings in every app: the terminal now looks in tags, and the browser looks in a local pack's title and description. The category menu lists the fixed categories in their order, then any other, in the terminal and browser as on the desktop.

### Fixed

- The appsec-reviewer agent finds its two security skills again after the Workshop renamed their pack to dev-workflow-skills.

- A skill or agent file that starts with a byte order mark is read with its front matter instead of being refused.

- The desktop app shows a skill's front matter apart from its text when the file has Windows line endings or blanks after the closing `---`, and a body line that starts with `---` no longer ends the front matter early.

- A platform plugin that writes lines it should not no longer fills the log with one warning a line: dropped lines are reported at most once a minute, with their count.

- A size just under the next unit reads `1.0 MB` instead of `1024.0 KB`, at every unit. A plan window of zero minutes is named "Plan limit". A turn length too large to count no longer overflows. In the terminal, a tab in a skill change's reason shows as a space, the team budget line counts steps the way the other apps do (`5k`), and "1 tool", "1 line" and "1 file" are counted in the singular.

### Security

- One set of hidden characters now guards every place the core cleans or checks untrusted text: bidi controls and marks, line separators, zero-width and other invisible format characters, blank fillers, variation selectors that hide bytes (FE00-FE0D, E0100-E01EF) and the Unicode tag block. Labels the model shows (`show` blocks, pins) and plugin listings now also refuse left-to-right and right-to-left marks, zero-width spaces, byte order marks and stray tags; emoji joined by zero-width joiners, soft hyphens and subdivision flags still work. A plugin's command line, programs and source address refuse every hidden character. Plugin file previews escape every hidden character, skill change reasons and team task lines drop or mark them, and MCP tool names reach clients cleaned.

- Workshop sources without a key are held tighter. No source but the official one can bring an agent named like a built-in one (`general` and the shipped agents), and such a folder is not used. Agents from an Unverified source are marked in `ask_agent`'s list and their prompt, and a skill's or agent's third-party text is now closed after it, with lines that forge its markers taken out. A damaged store record makes everything the store installed count as unverified instead of dropping the marks. `add_workshop_source` is refused at once in scheduled, headless and API chats instead of waiting for an answer, and the source's name comes from its address. A review's hash covers the item's kind and the pack.yml written for it, a first install shows its instruction file whole, one item's pinned files are capped at 32 MiB, near-duplicate names are caught more widely, and the official list's names stay taken while it cannot be read.

- The config file is read without following a link swapped in after its checks, without blocking on a FIFO, and only up to 1 MiB. The logs folder is refused when it is a symlink, as every other config folder already is. MCP sign-in tokens and shipped files are saved through the same atomic private write as the rest of the config, so two saves of a token never share a staging file and a failed save leaves none behind.

- The update check and the resource check read GitHub's answers up to a fixed size instead of without end.

## 0.76.0 - 2026-11-19

### Added

- Settings > Safety configures auto mode's arbiter: the model it judges on (empty uses the chat's) and its review prompt, shown in full with "Reset to default" and capped at 8000 characters. The prompt only guides: the answer format is fixed in code, an unclear or failed answer (or `ASK`) now goes to the user instead of denying, and the arbiter is still only asked about what the approval mode leaves to it.

- A chat can be linked from another one: "Copy link" in the desktop sidebar menu and the web chat menu, or `/link` in the terminal, copies `dusk://thread/<id>`; pasted into a message, it lets the agent read that chat's messages, and only a chat whose link the user wrote, through `read_history` with `thread`, read-only and paged as before.

- Every connector row now has a letter avatar: the first letter of its name on a tile whose color the name picks from eight theme colors, the same on every run, in the desktop connector cards and the web MCP list. A bundled icon slot is ready for icons from the signed catalog.

- Plugins can serve pull requests and CI for a host (switch plugin_contracts, off by default).

- Fork from a message: every message of the user and the agent shows "Fork from here" on hover, in the desktop app and the browser. It opens a new chat in the same project and mode, titled "<title> (fork)", holding the history up to and including that message with its tool results and attached files. When the chat was compacted before that message, the new one starts from that summary and the messages after it. Nothing running comes along. Protocol 35: `ThreadRequest::ForkAt { thread_id, message_id, cwd }`.

- At the end of a turn the agent can propose your likely next message, such as a yes to its question or "run the tests". It shows greyed in the empty message box of the desktop app, the browser and the terminal; Tab fills it in, typing hides it, Esc puts it away. It is never sent on its own and goes stale as soon as you send something or a new turn starts.

- The protocol is published as a JSON Schema in `docs/api/schema.json`, generated from the wire types, with the handshake types first. CI regenerates it and fails when it differs, and, while `OLDEST_PROTOCOL` is unchanged, when a property or variant was removed or a property became required, so the schema can only grow.

- Pull requests in more detail. A link in a chat to a pull request of the project's own GitHub repository is drawn in the desktop app as a chip with its state and title; under the pointer a card shows the author, when it was opened, the lines and files it changes and its state. A pull request in Changes unfolds to every one of its checks, failed first, with its workflow and time; a line opens the check's page, and the web client lists them under the row too. The core reads one pull request by number only from the project's own repository, keeps the answer a few minutes and reads each at most once at a time.

- Pull requests and their CI in the desktop's Changes module: the work tree's line with the repository name and its added and removed lines, then one row per pull request of the current branch and the project's other open ones, with its state (open, draft, merged, closed), title, number and lines, and a dot for its checks (passed, running, failed). A click opens the pull request on GitHub. The web client's project page shows the same list.
  A chat in the desktop sidebar shows a pull request icon with a count when its project's branch has pull requests, tinted by their worst checks; its tooltip names them.
  The core reads this through the GitHub CLI and keeps it fresh while a window shows the project: every 30 seconds while a check runs, every 5 minutes otherwise, at once after a change made through the app, and later after each failure. Without `gh`, signed out, or off GitHub, the list is left out with a quiet note.

- A question the agent asks has a Skip button in the desktop, browser and terminal (Ctrl+S): it skips only that question, the next one shows, and the agent is told to decide that one itself and say what it assumed. Esc and Decline work as before.

- A shell code block's Run button turns while its command runs; under the pointer it becomes an X that stops the command and everything it started, and the command card says it was stopped. A command run from a code block no longer holds up the app's other requests to the core while it runs.

- Skills now improve in practice: one built-in skill, skill-evolve, replaces skill-improve and skill-from-practice; loading a skill reminds the agent to update it when what worked differs; every skill change a tool makes, a deletion included, is shown in the chat with its diff and can be undone.

- TEAM mode: the chat writes a plan and the core runs it with a team. Each task goes to a member with a card, an allowlist of tools and the chat's approval mode; a command gate is run by the core and sends a failed task back twice at most; a task waiting for your confirmation no longer stalls the team and can be confirmed from the desktop plan row; a role can answer on its own model (`team.models`); what members and gates print is cleared of secrets before the lead reads it; and a team goes on after a restart. Other modes keep classic subagents; `limits.plan_graph: false` switches teams off.

- The web client catches up with the desktop: a clean install greets you with one "connect my own AI" button and a short form; a plan strip sits above the composer with a confirm for tasks waiting on you, and finished tasks fold under "Done (N)"; pinned messages show in a drawer at the top of the chat; the composer has a panel tab with the folder and one ring for the plan's usage limits; links to the project's own pull requests become chips with a card; a failed turn says so quietly with "Send again"; choice buttons are square; pull request rows show a passed/total CI count that lists the checks on a click.

- The desktop app greets a clean install, one with no provider connected, with one large "I want to connect my own AI" button; it opens a form with a name, an address and a token, which the core checks and saves as an OpenAI-compatible provider under the name typed (the address's host when it is left empty), the token going to the keychain, and the new chat starts on the server's first model. A failed check says plainly whether the address cannot be reached, the token was refused or the server is not OpenAI-compatible: a provider check now carries that kind as `failure` next to its error text. "Not now" hides the screen until the next start, and it does not come back once a provider is connected.

- The agent can suggest from the Workshop: `search_workshop` finds plugins, skills, packs, agents and connectors in the store, and `suggest_from_workshop` puts a card of up to six of them in the chat, when the user asks or a listing clearly helps. The rows are the store's own listings, never the model's text, and show whether each is installed now. In the desktop app a row's Add opens the Workshop's install with its confirmation, and a click on a row opens the listing; the browser shows the card with each listing's state, and the terminal lists it with `/plugins store <name>`, which now opens the Workshop narrowed to that name. Neither tool installs or switches on anything.

- Workshop supports third-party sources with an optional signing key. Sources without a key are marked Unverified and can offer commit-pinned skills, packs and agents. Each install or update requires reviewing the files and changes. The agent can suggest adding a source, which requires owner approval.

- The Workshop's listing page has a Contents tab: the file tree of the copy installed here or of the checked package, with a read-only preview of a text file (Markdown drawn, front matter apart; programs show their size only), answered by the core only for a path it listed, escaped and capped at 256 KiB. Single skills are offered on the Skills page under its own Discover | Installed switch (`StoreRequest::List` takes `kinds`), while packs and plugins stay under Plugins; a skill the Workshop installed is marked as from there. A format 3 plugin entry names the MCP servers (`mcp`), programs and skills it brings; they are lines of what the user agrees to, checked against its `plugin.yml`, shown on a Connectors tab with "Not added", "Added" or "Yours is used", and grouped in the install window as what runs on this computer or sends data elsewhere. A card's byline no longer carries the updated date, and each page opens on Discover while nothing is installed there.

- The Workshop reads list format 3, which says who made each entry (author, license, origin, categories), and still reads format 2. In the official list, work by somebody else than duskcode is marked Verified instead of Official; a list can only lower a tier, never raise it. Covers and screenshots whose header declares more pixels than 2400x1260 (3200x2000 for a screenshot), or an animated WebP, are refused before anything decodes them. The desktop Workshop shows "by author · version · N skills · updated date" on each card and page, categories as chips, the license and origin, a "Workshop  Discover | Installed" switch, and Overview and Skills tabs on a pack's page; the web client shows the author, license and categories.

- A skill or pack may come straight from its author's GitHub repository: the list pins a commit and the SHA-256 of every file, "Install from source" fetches exactly those files and refuses any changed, extra or missing one before writing anything, and the install keeps its author, license and source.

### Changed

- While the agent works, the chat shows what kind of work it is, each with its own quiet look: a spark that changes shape beside a shimmering word while it thinks, nothing but the growing text while it writes, three lines being written while it plans, a small live mark on the running step, a dot for each agent at work, a steady ring while it waits for you, and lines drawn together while it compacts. The desktop app, the browser and the terminal choose the kind the same way, and everything stands still under reduced motion.

- A pull request's CI in Changes is a small pill with a dot and "passed/total" on the row's second line, with a tooltip saying whether checks are in progress, passed or failed. Its window, "CI monitoring", groups the checks by state (Failed, In progress, Queued, Passed, Skipped) with a count each; a group unfolds to its checks, and Failed starts open.

- The three-dot pill over the message box is now a small tab on the box's top edge; it opens a panel attached to the box with the chat's project folder (a click opens it in the file manager) and small rings for the context and each rate limit window the provider reports (5 hours, week, requests and tokens per minute), their numbers on hover. Cmd+E (Ctrl+E) opens and closes it.
  The context ring no longer stands beside the box; it lives in that panel.
  Pinned messages moved to a thin "N pinned" handle at the top of the chat; a click pulls their list down over the chat, a second click or Escape folds it.
  The once/every-time button of a source now says that unpinning stops sending it with every request.
  The tab on the box's top edge shows only while the pointer is over the box or the tab itself, not anywhere over the chat; it stays while the panel is open or the tab has the keyboard.

- The real mouse is its own tool, `physical_input` (click, double, right click, scroll), off until switched on under Tools and asked for each use; `click` only presses through Accessibility on macOS, `scroll` is gone, and an old click asking for the pointer is refused with a message naming the new tool.
  The agent cursor glides to each Accessibility press (250 to 400 ms by distance, eased out), ripples where it lands and fades after three idle seconds; a missing Accessibility permission and a control that cannot be pressed now say what to do next.

- The page of connectors, skills, plugins, tools and agents is called Customize in the desktop app and on the web; Connectors is the name of its shelf of MCP servers only (the web's MCP tab is called Connectors too). A `gui.json` whose rail still names `connectors` opens Customize. Every shelf with something in the store has its own "Workshop  Discover | Installed": Connectors offers the plugins that bring an MCP server, Skills single skills and packs, Plugins plugins and Agents agents (`dusk_protocol::plugin::Scope` says which listings each shelf holds); Tools has none, since the store lists no tools. Discover on the Connectors shelf stays there instead of jumping to the Plugins Workshop, and an empty Installed list says "Nothing installed yet" with a button to that shelf's Discover.

- `project_graph` is now a file map, not a code graph: it answers what lies where in the project by file and folder names, as an indented tree that folds deeper folders to `name/ (N files)` to stay under 300 lines and 12 KiB, one folder of it on `path`, or the paths matching `find` (a part of a path or a glob). It walks the folder on each call as the change ledger does and stores nothing; the agent reads files itself. The tree-sitter parsers, the background indexer and its tables are gone: migration 0039 drops `graph_files`, `graph_symbols` and `graph_refs`, and the `tree-sitter` and `tree-sitter-rust` dependencies are removed. The tool name and `limits.project_graph` stay, so saved configs still apply.

- Pull requests and CI read through a neutral forge type. A project with no remote shows nothing; a project on another host shows "Pull requests on {host} come from a plugin."; a signed-out or missing gh shows a copyable `gh auth login` hint instead of "GitHub CLI is not installed or signed in".

- The desktop app's surfaces now stand at three heights drawn by one rule: the page, a raised card (a hairline, with a soft shadow on a light theme and a lit top edge on a dark one) and a floating menu or window with a deep shadow. Cards, the message box, menus and windows look the same on every page.
  A provider error in a chat is a quiet row with a thin red edge instead of a red slab across the column, and the error a chat ends with has a Send again button that sends your last message once more. A message that opens a turn has more air above it, and what a turn spent is on the line of "Worked for".
  The side panel lists every chat once. A switch at its top, "By project | Recent", chooses between the chats under their projects (those of no project after them) and one list by last activity; the choice is remembered. A chat at work shows a small turning ring instead of a dot.
  Every empty page says in one line what goes there and offers one button for the next step: a new chat, a new task, the Workshop, clearing the search, adding a project.
  A Workshop listing without a cover gets one made from its name, two theme colors run into each other with the first letter large and faint, the same on every machine, instead of a grey box.
  Rows, cards and tiles answer a press: the fill dips and the top edge sinks by a pixel until release.
  On macOS the app reads the system's "Reduce motion" setting at start and then draws its animations at rest.

- Desktop: a pull request in Changes shows its checks as a dot and a "passed/total" count; a click opens a window over the column with every check, kept live, in place of the list that unfolded under the row and the hover card. The right column's modules can be reordered by the grip that shows on a header under the pointer, or with Alt+Up and Alt+Down on a focused header; the order is kept in `gui.json`.

- The logo is the new violet icosahedron mark: the app icon on macOS and Linux (all icns and theme sizes), the title bar and welcome mark, the README, and the browser client favicon (16 and 32 px) and touch icon (180 px).

- The subagents' mascot is Sundown, a small sun half set on its horizon, in place of the pixel fox, in Desktop and the browser. Each activity has its own calm rhythm (thinking breathes under orbiting motes, writing bobs, searching darts its eyes under a turning light, reading traces a line, planning shuts its eyes under three stars, running rises with turning rays); a change of activity blends over 280 ms, done hops clear of the horizon once and failed sets below it and greys, and both then hold still. Mascots side by side blink and glance on their own.

- The desktop app moves with a little more care, briefly (120-250 ms, eased out) and only once, never while idle or on scroll, and not at all with reduced motion: a page switch (chat, settings, Workshop and the rest) fades in, new messages and blocks fade and rise in (not the ones already stored when a chat opens), a module of the right column dragged or moved with Alt+Up/Down slides into its new place, and the model, mode and plugin list menus open like the other menus.

- A nightly pre-release builds and publishes only the programs whose code changed since the previous tag, and its notes say which and where the rest are; full releases still build everything.

- The approval mode once shown as arbiter is called auto in every client; saved settings and chats keep working, and the terminal still takes `arbiter`.
  The plan strip in the desktop chat keeps each task's status in one column at the right edge.
  The desktop Todo panel shows open tasks first and folds finished ones under "Done (N)", closed until clicked.
  A chat shows it is at work in the desktop and web sidebars while its subagents or team members work, even after its own turn has ended.
  On the desktop Advanced page, clicking a limit's number lets you type it: Enter or leaving the box sets it within the limit's bounds, Escape keeps the old one.
  A picture in the desktop chat opens over the whole window: wheel, pinch or + and - to zoom, 0 to fit, drag to move, Escape or a click beside it to close.

- A step reuses the context the size check after the previous step just read, instead of loading the whole thread again, unless a message joined in between.

- System usage counts the processes the app started (MCP servers, plugin programs, commands, terminals) along with its own: memory and CPU show the total, and the desktop names each part.

- TEAM mode: when the lead runs the plan in a chat whose approval mode asks, the user is asked once, in the usual approval card, to let the plan's gate commands run unasked; the yes covers exactly the listed lines for that team, a gate added or changed later waits for the lead until the next run asks again, and a no leaves gated tasks to the lead's review as before.
  A chat keeps the mode the user last wrote to it in: switching the mode for another chat no longer pauses a team, and a lead woken by its team keeps TEAM mode.
  A member's hand-in that changed files outside its task's `files` waits for the lead with the paths named, and its gate does not run; ignored paths such as build output never count.
  Stopping a team kills the gate commands it is running. A gate runs at most `limits.team_gate_seconds` (300 by default) and a team at most `limits.team_max_gate_runs` gates (128 by default).
  Desktop: a long agent report in the chat list no longer makes the list jump when it scrolls back into sight.

- The desktop window had a second pass for evenness. The context ring is back beside the message box, with its percent inside; the panel over the box shows one ring for the plan's limits, the fuller of its windows, and a card under the pointer with a row and a bar for each window. The row "Using ChatGPT plan" over the box is gone: the card has the way to the plan's page. A request for approval has one filled button, the yes; Deny is an outline. The working row's counts stand at even distances and do not step as they tick. A terminal's sixteen colors, its selection and the panel's shade come from the theme, each theme its own; selected text in fields and messages is lighter again. The review page's buttons are the size of its fields. An agent's card shows two lines of what it is for, all cards one height, and what the tree could not read is a quiet group under it. Connectors' states stand in one column. Text sizes that stood beside the type scale now use it.

- The desktop window had a pass for evenness. The plan strip, a request for approval and a question now stand at the message box's own edges at every window width; the plan's rows have air under the last one and approval buttons are the size of the other controls. The panel's rings have a track that can be seen, so they read as meters. Reply options under an agent's question have a button's corners instead of a pill's. The tab on the message box's upper edge is out of sight until the pointer is over the chat (it stays while the panel is open or the keyboard is on it) and has the panel's color. The dot of a pull request's checks opens a "CI monitoring" card under the pointer: how many passed, run and failed, and a way to the checks' page. Selected text is easier to see, in the terminal too; the terminal's text starts where its tabs do. Pictures in the chat have round corners, the chevrons of a turn's rows stand in one column, a task without items draws no empty bar in the Todo, and the Connectors, AI and settings pages start and align alike.

- The default Dusk theme has softer, warmer off-white text and slightly warmer surfaces.

### Fixed

- Taking in a message and its effect on the goal (another agent's message makes proofs stale, the user's ends a wait for them) now happen together, so a crash between them no longer loses or repeats the goal change.

- An approval card no longer grows past the window with a long command: the command shows three lines and scrolls inside its box (lines wrap), "Show all" opens it up to the room the dock has, and the dock takes at most half the window, so Allow and Deny stay in view. Each command of a plan's gate approval gets the same box.

- A pending commit status of a pull request is listed with the queued checks, as the GitHub plugin lists it, not with the running ones.

- A long first line in a chat code block now wraps before the Copy and Run icons in the corner instead of running under them.

- A pull request a plugin may have made is never reported as "could not be read": the plugin's own words are shown, or that it may have been made and to check the forge. Its page must be on the forge's host.

- With plugin_contracts off a contract plugin is not confined at all, so no broker listens for it and no "cannot start here" shows.

- Scrolling up through a chat with long answers no longer throws the view to another message: the desktop keeps each message's parsed text while the chat is shown, so a long answer scrolled back into sight comes at its real height instead of empty for a frame.
  In the desktop terminal, Tab and Shift+Tab go to the shell (completion works) instead of moving the focus, and away from a Mac Control+C and the window's other Control shortcuts reach the shell while it has the keyboard.
  The desktop terminal selects text with the mouse: drag for cells, double-click for a word, triple-click for a line, Shift-click to extend; Cmd+C (Ctrl+Shift+C) copies it.

- Clicks on a plugin's phone screen did nothing: the overlay that records where the screen is drawn sat below the picture, so no press fell inside it. It is pinned over the screen now, and the screen sends touches by phase as they happen (`touch`, `scroll`, `key`, `text` events, in order), so a press, a long press, a drag, the wheel, keys and typed text reach the iOS Simulator. MCP tool calls tell the server the chat's project folder in `_meta`, so the simulator installs only apps built there.

- The mode list shows the summary of a built-in mode whose prompt file is missing or blank, from the prompt the chat actually uses.

- A source sent once goes to the model in full with one request only; later steps of the same turn name it by its path instead of sending it again.

- The Agents page no longer lists a warning for every agent of a Workshop pack that is not installed.

- "New branch" on the review page switches to the new branch, carrying the work tree's changes along.
  A failed commit keeps the typed message.

- The chat list, every turn loaded, the plan view, picture cards, agent answers and deleting a chat no longer read whole threads or whole tables: new indexes and single-row queries find what they need. The token panel and the goal checks now end on a damaged database whose agent threads point at each other, as the other walks of the thread tree already did, and the task board takes `#id` as printed and prefers an exact id.

- A team no longer believes its chat is in TEAM mode when the chat's stored mode is one that no longer exists; the chat runs in the setting's mode, and the team follows it.

### Security

- A contract plugin call runs in a session of its own, with no controlling terminal of the core's to push keystrokes into.

- On Linux a contract plugin call handles every file right the kernel's Landlock knows, truncation and device ioctls among them, so it can no longer empty a file in your home or the project it may only read; where Landlock is older than Linux 6.2 such a plugin does not start and says why.

- No plugin opens the keychain: a manifest that asks for `keychain` is refused, and a plugin that may connect and read is shown that it can send what it reads to the addresses it may reach.

## 0.75.0 - 2026-11-18

### Added

- The Workshop reads store format 2 (kind, category, tags, cover, stars, dates) and
  mirrors added under `workshop.sources` in `config.yml`, each pinned to its own key;
  listings carry a tier (Official, Verified, Community, Local), sort in the core, offer
  semver updates, and "update all" skips updates that ask for more.
- The terminal client keeps threads in tabs: Alt+T opens one, Alt+W closes the shown one,
  Alt+Left/Right and Alt+1..9 move between them, and `/tab` does the same. Once there are
  two, the tabs stand in the header where the title was; a tab in the background keeps
  taking its thread's events and marks work, a question or an end not yet seen. Closing a
  tab stops nothing: a thread still at work is closed once its work ends, and its tab comes
  back if the agent asks something meanwhile.
- A running command in the terminal transcript offers a background button beside hide and
  copy; it sends the command to the background as Ctrl+B does, and the agent goes on.

- Two helpers so every client decides the same: `Checks::summary()` words the head of a Checks block ("3 passed · 1 failed"), and `Question::light()` says whether an `ask_user` question is short enough to be drawn as reply buttons.

- The web client keeps the blocks the agent shows with the `show` tool (a flow, a list of checks, reply choices) as their own items of the chat, live and after a reload, in place of the tool step of the call. Until each kind has its own view a block is drawn as its plain text in a frame marked "From the agent"; a call that was not shown stays a tool step. `show` is still off by default, so nothing changes until it is switched on.

- The web client now draws what the agent shows: a flow as stacked layers with cards and arrows, a list of checks with a glyph and word for each state and a summary, and reply choices as pills under the answer. A short `ask_user` question is drawn as the same pills instead of the card, with "Other..." opening the card. Pills answer only while they are the last thing in the chat. A `{{tone: label}}` in an answer is a coloured label in one of six tones. The working row keeps its place while the turn runs: elapsed time in a box of fixed width, and the words change for a wait on the provider or the user and for compaction. All of it is text from the model drawn as text; `show` is still off by default.

- A change ledger: the files each command changes in its project are found by walking the project before and after it, with or without git, and recorded with their thread, turn and call, sizes, a content hash and, when the text before was read earlier in this run, a capped unified diff (never for `.env*` files or anything under `.ssh`). Recording is on by default (`limits.record_changes`) and also feeds the chat's list of changed files; clients read the ledger with `WorkRequest::FileChanges` (protocol 16). The agent's read-only `changes` tool asks it by path, time and thread, and stays off until `tools:` switches it on.

- Community files: a Code of Conduct, issue forms for bugs and feature requests, a contributor path for a first change and for writing a skill, and a README note on the maintainers' working notes.

- Compaction that keeps the recent tail, behind `limits.compact_tail` (off by default): the summary covers only the older part, and the newest messages, at most `limits.compact_tail_tokens` (16,000, from 2,000 to 64,000) and never more than a fifth of the input limit, stay word for word; a cut never parts a call from its result, and when none keeps a tail everything is summarized as before. `limits.compact_early` (off by default) also compacts between turns once the context passes 60% of the input limit. With `limits.stub_results` on, a compaction puts the kept tail's old results away at once and its summary ends with an index of up to 30 stored results it covers. The summary prompt asks for a "Decisions" section only with `compact_tail` on and a "Stored results worth reading" section only with `stub_results` on; with both off it is unchanged.

- Computer use: `computer_actions` runs up to 20 clicks, typing, keys, scrolls and
  screenshots in one call, checked and asked for together before the first runs, with
  every click read in the picture taken before the batch. Every client and chat platform
  lists each step of the request; tool switches, plugin hooks and the arbiter judge each
  step as if it were called alone. `press_keys` now refuses line breaks and control
  characters in the keys and shows them by their normal names. A chat platform
  gets a request whole or cannot allow it: one too long for its message can only be
  denied there and is answered in the app.

- An optional solid fill for the desktop's destructive confirmations: a palette that sets `danger_button` (all built-in ones do) draws Remove, Delete and Remove all as a clear red button with a readable label instead of the kit's pale tint; a palette without it looks as before.

- The desktop's transcript keeps a block the model showed with `show` (a flow, checks or reply buttons) as its own item and row, in place of that call's step, live and in a reopened chat alike; until each kind is drawn it shows as its plain text in a card marked "from the agent". A call that was not shown stays a step, and nothing changes while `show` is off. The working row moved into its own file.

- The desktop draws what the model shows with `show`: a Flow as stacked layers with their cards in a grid, a Checks list with state glyphs and its summary, and reply buttons under the answer. A short `ask_user` question is answered with the same buttons instead of a card; they are live only after the turn ended and while nothing came after them. The working row has fixed boxes for the elapsed time and the step, shows the provider wait and the wait for your decision with the protocol's words, and its figure stands still for a decision or with reduced motion.

- Desktop: a plan strip above the composer, one line with the plan's counts from the core, its bar and the task in work, unfolding (Cmd+P, Ctrl+Shift+P) to numbered rows with a state glyph and word, six in sight in a virtual list; and a views tab on the composer's edge (Cmd+E, Ctrl+E) whose menu opens the Overview. The board follows `TaskChanged`.

- Episodes are written down, behind `limits.episodes` (off by default), for a chat whose folder is a saved project: a `fixed` one when the same error came back twice or more in a turn and then a foreground `run_command` of the same program and first argument exited 0 (the error that failed last, with the attempts, the passing command and up to four files the change ledger recorded in between; three a turn at most), and a `verified` one when a goal's verification passes (its objective and its command checks). The failure ladder's count now also runs for `limits.episodes`; its notes still need `limits.failure_ladder`. With `limits.episode_lesson` also on, the result of the passing call asks the model to end its answer with a `Lesson:` line, which is cleaned and stored on the turn's episodes. A new `EpisodeRecorded` event says an episode was written, and the eval runner counts it as `episodes`; the protocol is at version 19.

- An episode store in the state database (migration 0035): a project's episodes, each what ended a problem in it, with a trigram search index, counted again instead of copied when the same one recurs, at most 500 a project (the least seen, oldest go first), kept when their chat is deleted and removed with their project. Searches take only the words of a query, each as a quoted phrase, so query text is never read as search syntax. Nothing writes or reads episodes yet.

- The eval runner records a token ledger per run (cached, uncached and cache-written prompt tokens, completion and reasoning tokens), provider retries and re-runs of identical tool calls, and prints tokens per solved task next to the pass rate. A timed-out run now keeps what it spent and is left out of the per-run means. `--set NAME=VALUE` changes a key of the run's config to compare a mechanism on and off, refuses unknown keys, and is recorded in the report so `--compare` shows what differed.

- A failure ladder for a model stuck on one error, behind `limits.failure_ladder` (off by default): when the same error comes back within a turn through calls that differ, the third time its result tells the model to stop varying the call, the fifth asks for a different plan, and the eighth ends the turn as failed with the error and the attempts, without running the rest of that step's calls; a subagent reports that failure to its asker, and a goal pauses. Two errors are the same when the tool, the program a command runs and the last error lines match once numbers, paths, durations, hex ids and quoted text are made alike; digits inside a name such as `test_1` stay, so working through numbered tests is not a loop. The thresholds are `limits.failure_note_at`, `failure_replan_at` and `failure_stop_at` (3, 5, 8). A new `RepeatNotice` event says when the core stepped in, for the existing note on an identical call too, and the eval runner counts it as `repeat_notices`, with turns it stopped as `repeat_stops`; the protocol is at version 13.

- Git from the app: the core stages, commits, branches, merges with a conflict list, adds and removes worktrees, fetches, pulls fast-forward only and pushes without force, and reads and opens pull requests through `gh`; the desktop Changes page stages, commits, makes branches, pulls and pushes (protocol 27).

- The indexer of the project graph: with `limits.project_graph` on (off by default), one background worker keeps the symbols and refs of each saved project current. It refreshes a project when a thread starts in its folder, indexes the files the change ledger recorded as they change, and refreshes at the end of a turn the ledger could not record. A file whose size and change time are the stored ones is not opened, links are never followed, `.env*` files and `.ssh` are never read, and a project past 50,000 files, 20,000 source files or 1,500,000 refs has no graph. Nothing reads the index yet.

- The parser of the project graph: one Rust file in, the names it defines (functions, methods, types, traits, constants, modules, tests, each with its parent and its lines) and the names it refers to (uses with the first line and a count, imports with their path as written) out. Nothing calls it yet and no switch turns it on; the store and the indexer come next. It reads source as untrusted input: files over 512 KiB, lines over 5,000 bytes, more than 2,000 symbols and parses over 250 ms are skipped with the reason, names are identifiers of at most 128 characters, and the text of strings and comments is never kept. Adds `tree-sitter` 0.27.2 and `tree-sitter-rust` 0.24.2, pinned exactly and linked statically.

- The store of the project graph, behind switches that stay off: migration 0034 adds `graph_files`, `graph_symbols` and `graph_refs` (the structure of a saved project's source, never its text; removed with the project), and the core can replace one file's rows in a transaction, remove files, read stamps and counts, and answer `where`, `uses`, `touches` (with the files the change ledger saw changed in the same turns) and `tests` from it. Nothing builds the index yet. `limits.project_graph`, `limits.episodes` and `limits.episode_lesson` are new switches, all off, read by nothing yet; the tool names `project_graph` and `recall` stay off until `tools:` switches them on.

- The `project_graph` tool: the agent asks where a name is defined, which files use it (rows matched by name alone start with `?`), which files depend on a file, with its tests and the files changed with it, and which tests cover a file or a symbol, answered from the project's index in at most 16 rows and 2 KiB. A file changed on disk since it was indexed is marked and indexed again. It stays off until `tools: { project_graph: true }` and is offered only once the index of the thread's project is ready in this run (`limits.project_graph`).

- Pinned messages in the core: `ThreadRequest::Pin` pins or unpins one of a chat's messages (at most eight, the user's and the agent's words), `ThreadRequest::Pins` reads them, and `ThreadEvent::Pins` tells every client of the chat after a change or an /undo. A pin carries a plain one-line excerpt the core cuts to 120 characters and whether a compaction summed its message up; it goes with its message and its chat, and nothing of it reaches the model. Protocol 26. The desktop shows a 36 px bar of the pins at the top of the chat (a click or Cmd+Shift+P goes to the message, the chevron lists them all with an unpin button) and a pin button among a message's tools; the terminal names the first pin in its header and takes `/pins`, `/pin` (the last answer) and `/unpin N`.

- The plan's store (migration 0036): a task has a status (open, claimed, running, blocked, review, done, failed), the tasks it depends on, the files only it may change, an owner thread and a lease; `done` stays for older clients and always equals `status = 'done'`. A plan is the tasks of a chat's root thread, shared by the agent threads under it and reached from no other chat. The store adds many tasks in one call with dependencies between them, refuses a cycle, answers what is ready, gives a task out atomically, and makes every other move of the state machine as one checked transaction. Nothing calls it yet: the board and its tool work as before.

- The lead's plan form of `tasks`, behind `limits.plan_graph` and only for a chat in ORCHESTRATOR mode: `add` writes the whole plan in one call (keys, `after`, role, files, acceptance, gate or confirm, brief, phase), `edit`, `show`, `review`, `fail`, `reopen`, and `run`/`stop` through a seam the team runtime fills. Files are resolved inside the project, roles are checked against the agents catalog, gates by the goal's rules; a call run again after a restart changes nothing more. Anywhere else the tool is byte for byte the board, which no longer touches a task the team has given out.

- A turn whose provider cannot serve it now (rate limited, out of quota, out of reach, overloaded) waits and goes on by itself instead of failing: the wait is stored with the turn, outlasts a restart, ends at the user's stop, ends early at the user's message, and gives up after a day with the same `TurnFailed` as before (`limits.wait_for_provider`, on by default; the eval runner turns it off). A context too large for the model is compacted and the step tried again, twice at most, and with `limits.shrink_context` (off by default) a summary whose own request is too large covers the older half. A turn a restart resumes now tells a bot it is at work, an agent stopped by a restart wakes the agent that asked it, the answer to a restart's question reaches the thread with no model chosen and is never taken from an older tap, and the texts about a cut-off call say it may still be running.

- The `recall` tool: the agent asks what ended a problem before in this project and gets up to three notes from earlier turns (an error that kept coming back with the call that passed, or a check that passed), at most 2 KiB, only from the project of the thread's folder. It stays off until `tools: { recall: true }` and is offered only while the project has an episode; nothing records episodes yet.

- A turn cut off by a restart now goes on where it stopped instead of ending as interrupted: a call that may simply run again is run, and one that may already have taken effect is never repeated without asking (Continue, Check first or Stop); an agent in that case stops and its chat is told. A turn left more than `limits.resume_within_seconds` (an hour by default) asks before it spends tokens, and an interrupted goal review runs again while attempts remain. Calls skipped because the same error kept coming back now say so instead of blaming the user.

- Shaped command output, behind `limits.shape_output` (off by default): the output of `cargo` (build, check, clippy, test), `pytest`, `npm`/`pnpm`/`yarn`, `tsc` and git transfers is sent to the model without build progress, passing tests, install notices and transfer progress, with identical warnings and lines folded into one with a count, and ends with a line saying how many lines were left out and that `read_history {"result": N}` returns the whole output, which stays stored. Errors, failures, warnings and `file:line` lines always stay; piped or chained commands, programs without rules of their own (their output may be a file's content), diffs, file dumps and lines that cannot be followed are sent unchanged, repeated lines included. The shaped text is decided once when the result is stored and kept in a new table, so requests stay the same bytes. Clients get `ThreadEvent::ResultShaped` (protocol 18) and ignore it; evals count shaped results and the tokens they save.

- Workshop items can show up to 8 screenshots with captions in their detail window: format 2 lists name them like covers (`.png` or `.webp`, at most 1 MiB, checked by size, SHA-256 and first bytes), listings carry their count and captions, and `StoreRequest::Screenshot` fetches one only as the last signed list named it. The cover response is now `Response::Media`, shared by covers and screenshots.

- The `show` tool lets the model put a structured block in the chat instead of drawing it in text: a flow of layers joined by arrows, a list of checks with their states, or two to four reply buttons under an answer. In its own text the model can write a coloured label as `{{success: Passed}}`, from a fixed set of tones each client maps to its theme. Blocks are stored with the call that made them and read back as plain text by `read_history`; The tool is off until the clients draw blocks; `tools: { show: true }` in the config switches it on (see `docs/blocks.md`).

- Eval reports count stub moves, the results they put away and the tokens they saved, `read_history` retrievals of one stored result, and finished compactions; the means line and `--compare` show them, and older reports still load.

- With `limits.stub_results` on, old results of `run_command`, `read_file`, `search_files` and `read_history` are put away before a step when it pays for the provider cache it breaks: each is sent as a one-line stub that names the `read_history {"result": N}` call that returns it, `run_command`'s description says to read one back instead of running again, and the thread reports each move as `ThreadEvent::ResultsStubbed` (protocol 17). Moves never touch a message at or before the newest stub, and Anthropic providers move only once the cache is cold. It stays off by default.

- The `read_history` tool can return one stored tool result by its message number, paged by lines or searched with context; it stays off until the stub store brings its switch. The read-only `jobs` and `changes` calls run together with other reads, and files read together with `paths` feed the change ledger like a single read.

- Stubs for old tool results: a stored stub can be sent in place of a tool result's text, with the context size counted to match (`limits.stub_results`, `stub_keep_steps`, `stub_min_tokens`). Nothing changes until `stub_results` is switched on, and nothing writes stubs yet; the full text always stays stored.

- Eval tasks for teams, from the design of the plan graph: `team-fan-out` (four independent modules), `team-chain` (schema, API and command line, each needing the one before), `team-chain-kill` (the chain with a kill) and `team-small` (three short tasks at once, to see what a plan costs when none is needed). Each part has its own files and check command, and the tasks run for one agent as well. A task's `run.yml` may set `kill_after`: the runner kills the core at a tool event picked by `--seed` and starts it again on the same folders, to test recovery; the report records where.

- The protocol of the plan graph and teams (protocol 21): a `Task` now carries its `status` (`TaskStatus`: open, claimed, running, blocked, review, done, failed), dependencies, role, phase, acceptance, brief, gate (a `GoalCheck`), files, owner, attempts, reworks, what it waits on, note, model and the steps, tokens and changes of its turns; each new field has a default, a task without a status takes it from `done`, and one whose `done` and status disagree is refused. New requests `WorkRequest::PlanTasks`, `Team`, `ConfirmTask`, `StopTeam` and `SetTeamBudget` (a `TeamBudget` refused past the largest ceilings), answers `Response::PlanPage` and `Response::Team`, and events `ThreadEvent::TaskChanged` and `ThreadEvent::Team`. Scopes classify the requests (reads as thread reads, confirm and stop as thread writes, the budget with the approval mode); the core does not serve them yet and answers with an error.

- The team's runtime in the core (`runtime/team/`), behind `limits.plan_graph`, which stays off: with it on, in ORCHESTRATOR mode, the lead's `tasks` `run` has the core carry out the plan with no model call of its own. It gives each ready task to a member, a thread of its own under the chat with the task as its first message, the chat's approval mode and no tool to start agents, change the plan or write memory; keeps a 120 s lease on the task while the member works and gives it out again when the lease runs out, three times at most; takes the member's answer as the hand-in; and ends the team when every task is done, a budget of steps, tokens or time is spent, it is stopped, or nothing can start and the lead changes nothing. The lead is written to in one line of 400 bytes at most, only when a task waits for it, failed or is blocked, and at the end. Command gates are not run yet: such a task waits for the lead's review.

- The plan and team requests are served: `PlanTasks` pages a chat's plan, `Team` reads its team, and `ConfirmTask`, `StopTeam` and `SetTeamBudget` change it as the user, each announcing `TaskChanged` or `Team` to the clients that may read the chat. A task now carries all its fields on the board too, with its steps, tokens and changed files counted from its turns.

- The team's store (migration 0037): one team a chat, kept on its root thread, with a status, the reason it ended and a budget of members at once, steps, tokens and minutes. A run starts within the user's ceilings and, after an end, starts again in the same row; the lead may only lower a running team's budget, the user may raise it up to the ceilings. What a run used is counted from the model calls of the chat's whole thread tree since it started, never stored, and one check tells the dispatcher whether another task or step may go ahead or which budget is spent. Ending a team gives its tasks at work back to open. A team is reached only through a thread of its own chat. Nothing calls it yet.

- Settings for teams of agents, all off or at their defaults and read by nothing yet: the `limits` switches `plan_graph`, `task_packets`, `member_worktrees`, `peer_messages` and `procedures`; the ceilings `team_at_once` (1 to 8, at most `max_agents_at_work` in effect), `team_max_steps` (10 to 5,000), `team_max_tokens` (100,000 to 100,000,000) and `team_max_minutes` (5 to 1,440); and a `team` section with `model` and `models` per role, as `provider/model`.

- The terminal shows a block the agent made with `show` (a flow, checks or reply choices) as its own entry in place of the tool step, live and in a reopened chat, as its plain text under a head that says it is from the agent; the boxed drawing comes later. Labels `{{tone: label}}` in the agent's text are drawn in the tone's colour on the raised surface (a new `WARNING` yellow for warnings), stay whole when a line wraps, show as `[label]` with `NO_COLOR`, and copying a message copies their words without the braces.

- The terminal draws the blocks the agent shows: a flow as a box a layer with its title in the border, cards in columns and an arrow between layers (the emphasised layer in the accent; under 60 columns it stays plain text), and checks as one line a check with a glyph for its state, its counts at the right and the summary above. Both still say "from the agent". `show` is still off by default. The terminal also shows reply choices from the agent, and a short `ask_user` question, as one row above the message box (`reply · from the agent  [1] Yes  [2] No`) while they are the last thing in the thread; Alt+1 to Alt+4 answers with the label (while the row is shown they take the place of the tab shortcuts of the same number), and a short question also takes the plain number or Enter on the row under the cursor. A longer question keeps its card.

- The working row shows what the running turn has used, counted by the core: `Working · 2m 14s · 18.4k tokens · step 7` in the desktop and browser chat, ` · 18.4k tok · step 7` in the terminal footer. A new `TurnProgress` event carries the turn's steps, tokens and cost after each model call, and every `Turn` carries the same totals, so a chat opened mid-turn and a finished turn's fold show them too. Clients no longer count steps or diff the thread's spend, and they share one number format (`short_count`). Protocol version 22.

- A running turn can wait, for the user's decision or for a provider until a set time, and the wait is stored with the turn (migration 0030) so a restart finds it; clients get a `TurnWaiting` event and one shared line for it. Protocol version 15.

- The Workshop installs skills, skill packs and agent packs, not only plugins: one package for any system, unpacked under the plugin rules into `skills/` or `agents/`; updates and removal keep files you edited. Skill packs, the built-in skills as `duskcode` among them, can be switched off whole (`skill_packs:` in `config.yml`). Two built-in skills are new, `computer-use` and `token-thrift`; the other skills and most agents moved to Workshop packs, and copies earlier versions installed stay as your own.

  A Workshop pack must name the skills and agents it links to by path (`duskcode-agents/backend-engineer`); an ignored test (`DUSKCODE_WORKSHOP_DIST`) installs the built packs and checks every link resolves.

- The Workshop is a storefront in the desktop app, the terminal and the browser. A featured hero of official picks with a strip of their covers, then shelves of capsules: Official, Verified, Community, the core's New, Recently updated and Top rated picks (`StoreList.picks`), and the built-in and local packs, each with "See all". Capsules keep the art's 1200x630, show Installed or Update on the cover's corner and warn when another source offers the same name. One Filters button beside the search opens Sort, Category, Tier and Kind, and what is on shows as removable chips. A listing opens a window like a store page: a gallery of its cover and screenshots with captions, arrows, a strip and the Left and Right keys, its facts, tags, buttons, warnings, permissions, page and dates. A pack has a page with its skills and their switches. Sources that could not be read get a line each, installing names the source and tier, and "Update all" shows what was updated and what was left with why. The browser browses and switches but does not install; the terminal keeps its keys (Tab for the category, Ctrl+O for the order).

### Changed

- An answer to the agent's questions is one rounded card in the desktop, browser and
  terminal clients: a row for each question, the chosen options and your own words muted
  under it, "Declined" for a refusal. It is read back from the real `ask_user` calls, so
  text that only looks like an answer stays a plain message.
- A model call that stays silent can be given up on sooner or later: Advanced settings now
  hold the seconds of silence before a call is dropped and the tries of one call, in every
  client. The defaults are the old 120 seconds and 6 tries.
- Icons: the changes, the branch and Version control use git icons instead of the GitHub mark, and Connectors uses a blocks icon, in the desktop and browser clients.
- Phone panels are calmer: a toolbar's device menu is the device's name over its
  system, icon buttons are small with their names as tooltips, a centered row of icons
  is one small bar under the screen, and Shut down stands apart behind a rule and warns
  under the pointer. The phone grows to fill the panel, with a thin bezel, a light rim
  and the screen centered in it.

- The Workshop shows stars only where they are honest. A listing of the official list or of a verified mirror shows none: its count was the Workshop's own repository's or a vendor's whole repository's, not the item's, and the core drops it whatever the list says. A listing from a mirror you added shows its count only beside the GitHub repository its page names, as "122 GitHub stars of owner/name", on the listing's page, never on a card. The "Top rated" shelf and the "Most stars" sort are gone from every client, so a mirror cannot push its items up by writing a big number. `Listing.stars` became `Listing.repo_stars`, and the protocol is version 24.

- The Statistics module is now the Overview in every client: progress and members of the plan's team, tokens, context, changes, tool activity and an event log, each section absent when it has nothing to say. The new `WorkRequest::Overview` and `WorkRequest::Events` (protocol 23) answer from the core: tool runs from `tool_executions`, lines changed from the change ledger, and the log from the thread's turns and team, so no client counts them any more. The desktop draws it in the right column and as a page ("Open"), the browser as a tab that widens, the terminal in the rail (with the plan's line and members) and in `/overview`.

- A failed model call now says what happened, such as "could not reach api.example.com: connection refused", instead of "provider completion request failed". Provider failures carry a kind (unreachable, timed out, rate limited, overloaded, auth, quota, refused, too long, interrupted) that decides retries and reaches clients in the `Retrying` event with the planned wait and the attempt limit; the log gets the underlying cause without URLs, keys or request bodies. Retry jitter comes from the system's random source. Protocol version 12.

- `read_file` can read several files in one call: with `paths` (2 to 8 files, each from its start) every file comes back in a section headed by its path, a file that cannot be read gets its own error line, and the sections share the 64 KiB cap equally; it is behind `limits.read_many_files` (off by default), and with it off the tool is offered exactly as before. The read-only calls of one step (`read_file`, `search_files`, `read_history`, `load_skill`, and MCP tools that say `readOnlyHint`) now run together, at most 8 at once, with results stored in call order as before; `limits.parallel_reads: false` runs them one by one.

- Releases follow the rust-lang model: nightlies are tagged on `main`, beta pre-releases on `beta`, full releases on `stable`; `main` is promoted to `beta` and `beta` to `stable` by merge commit, and the release workflow and CI follow these branches instead of `release/X.Y`.

- Tools now say whether a call may be repeated after its result was lost; nothing uses it yet.

- When a provider fails, the chat shows one retry row that updates in place with a countdown to the next attempt, instead of a growing list of retries. The providers settings page shows whether each provider is answering or failing.

- A provider that cannot answer no longer fills the chat with a row per attempt and two error rows. A model call being tried again is one state that each `Retrying` replaces and the call's first answer ends (`transcript::retry_row`), and a failed turn ends with one `TurnFailed` event that carries the kind and the number of attempts; it is stored with the turn and shown again when the chat is opened. A host that cannot be reached, or does not answer in time, is tried for `limits.retry_unreachable_seconds` (300 by default, 10 to 3600) instead of `max_attempts`, so a short network drop costs no turn; the event's `max_attempts` is then empty. The status carries each configured provider's health (answering since, or failing with a kind since, and when it last answered), and changes only when that class changes. `ProviderUnavailable` is now `NoModel` and means only that no model is chosen. Protocol version 13.

- The `show` tool is on by default, since every client draws its blocks; `tools: { show: false }` switches it off. The desktop draws the labels in an answer (`{{success: Passed}}`) in their tone, as the browser and the terminal do. `scripts/clean-build.sh` removes build artifacts not used for a week.

- With `limits.stable_prefix` (off by default; the eval runner turns it on with `--set`), a thread keeps each tool's description as it first showed it until its next compaction, so a memory rewritten through `remember`, or a skill or an agent added mid-thread, no longer changes the start of every later request and the provider's cache of it holds. Tool schemas no longer carry the integer widths schemars names (`"format": "uint64"`) or `null` in an enum of a field that is a string, which every request paid for.

- The finished features are on by default: `failure_ladder`, `shrink_context`, `stable_prefix`, `read_many_files`, `stub_results`, `compact_tail`, `compact_early`, `shape_output`, `project_graph`, `episodes`, `episode_lesson`, and the `changes`, `project_graph` and `recall` tools. Each can be switched off in `config.yml` (`limits:` and `tools:`). The team features stay off.

- The protocol is version 20: the Workshop's `StoreRequest::Screenshot` and `Response::Media` changed its shape. A screenshot is in the same scope area as a cover, reading the store, so a browser may fetch it and a scope bound to chats may not.

- The Workshop panel in the terminal uses up to 100 columns instead of 70, and shows a listing's kind in brackets at the right of its name. Bidirectional controls in store text are removed with the other controls.

- Links to the Workshop use its new name, `duskcode-workshop`: the repository was renamed and its page moved to `https://drobov1tya.github.io/duskcode-workshop/`.

### Fixed

- Pictures in the desktop chat keep their proportions and are never enlarged, and all of them
  have lightly rounded corners.
- The interim remarks of a running turn no longer fold away after the next step when the
  desktop or web client opens a chat whose turn was already running; a chat is now in
  place before its thread opens, and a client that joins mid-turn is told the turn is
  still going.

- The browser's Workshop draws the desktop's card, placeholder, grid and hero. A card has one height whatever its text: the cover at 40:21, cropped to fill, with nothing drawn over it; the name and kind; two lines of text, the first taken by a warning (a name another source offers, or why it cannot run here); the tier mark and one slot that says the state or that installing happens in the app. A listing without a cover shows its kind's glyph, drawn in the page, with a shimmer while the cover comes and an "Offline" mark when it failed without a network; a failed cover is asked again on the next read. The hero, the shelves and the results share one grid of 1 to 4 columns from the page's measured width; a shelf shows one row and pages by a row with its arrows instead of scrolling sideways. The hero is 280 px high with dots and keeps the keyboard focus when it changes.

- The Workshop's listing window keeps the gallery's caption whole above its fold in a short window, a cover still coming shows the kind's quiet glyph and "Loading" instead of an empty box, and the remove confirmation starts with the keyboard on Cancel and its Remove button outlined in the danger colour.

- Desktop Workshop: a card's cover is rounded inside its border at the card's inner width, nothing is drawn over it, and every card of a row is one height with two lines of text and a footer of the tier mark and one slot (a button or a state). A listing without a cover shows a quiet placeholder drawn in code with its kind's glyph, an empty box while the cover comes, and "Offline" when it could not be fetched while the store could not be read; the pale letter tile is gone. The hero, shelves and results share one grid of one to four columns measured from the page's own width, and the hero is one card 280 px high with dots instead of a strip of thumbnails. A listing's window puts its cover in a header, shows only screenshots in its gallery on a 16:10 stage fitted whole, gives Remove the danger colour apart from the main action, writes dates as "11 Nov 2026" and shows its page's host and path; a link that names a user before its host is not shown. Skills, tools, MCP servers and installed plugins are rows of one card instead of fixed 360 px cards that left the right edge ragged. A listing at work shows its turning ring beside "Installing".

- The Overview opened as a page has a Back button and Escape returns to the page it was opened from, and its progress bar stays one bar (one segment a status, not a segment a task) with 200 tasks, in the desktop and the browser client. The `fake=overview` screenshot step shows a board of 200 tasks, and the `screenshot` build compiles again.

### Removed

- Design documents, plans, measurement logs and HTML mockups left the repository (they live with the maintainers); `docs/features.md` now says what the shipped features do and which switch turns each on.

### Security

- CI checks the supply chain on every pull request: cargo-deny (RustSec advisories, licenses, crate sources), osv-scanner over the lockfiles and gitleaks over the history; Dependabot proposes weekly cargo and action updates. CI also builds the web client for wasm and checks Linux arm64; releases are built with the same Rust 1.99.1 as CI and carry a CycloneDX SBOM of each program.

- Every client attached to the core now carries a scope, and the core checks each request against it before anything runs. The terminal and the desktop app have the full scope. A browser has the same reach as before, but the core enforces it now instead of the web bridge: no stopping the core, no terminal, no plugin parts, no Workshop installs, no switching a plugin on, no file writes and no config text of a saved MCP server. A scope can also be bound to chosen chats, which then are the only ones a client can read, drive, list or hear from; nothing uses that yet.

- Episodes are cleaned before they are stored: every text of one is made plain as a stub is (one line, no invisible or bidirectional characters, no brackets of its own, so it cannot pass for a harness note), loses every value of the project's variables (`<secret>`) and everything shaped like a secret (`<redacted>`: the value after words such as `token`, `password` or `Authorization`, keys with a known prefix, PEM blocks, the user part of a URL, long runs of base64 or hex), and is cut to its column. An episode is not written for a folder that is not a saved project's, or when one of its commands names an `.env*` file or anything under `.ssh`. Nothing records episodes yet.

- The project graph could store text from a comment as a name. While tree-sitter recovers from a syntax error the Rust grammar reads comments and strings as code, so a stray byte followed by a doc comment turned the words of the next comment into symbols; and a comment inside a `use` path was stored with the path even in a file with no error. The text of every string and comment is now replaced by spaces before the parser reads a file, by a lexer that follows the compiler's rules, so in a file the compiler can split into tokens none of it reaches the index. A file with unpaired quotes is still best effort: what follows the broken quote is dropped.

- Fixes from a security review of the project graph, episodes and shaped output. The graph now also caps a project at 400,000 symbols, and a refresh at 50 files too slow to parse or 30 s of reading and parsing; past either the project has no graph, as past the refs cap. An episode is cleaned from the whole failing command and error lines (up to 16 KiB) and cut only afterwards, so a key or a project variable cut in half by the failure ladder's 100- and 400-character listing no longer escapes redaction, and a `.env` named late in a long command is refused; the ladder's notes to the model are unchanged. Changing a saved project's folder now deletes the episodes and graph of the old folder instead of carrying them to the new one, and removing a project or an episode updates whether `recall` is offered. Shaped output no longer folds repeated lines for programs it has no rules for (their output may be a file's content), and a cargo warning counted by its rule is not counted again.

- The MCP client takes rmcp 3.10, which caps the body a hostile MCP server can send (RUSTSEC-2026-0462).

## 0.74.4 - 2026-11-16

### Fixed

- The core compiles on Linux again: the macOS overlay helper stays on macOS, and
  plugin executable lookup has an explicit path type on Linux.

## 0.74.3 - 2026-11-16

### Added

- On macOS, the iOS Simulator and vphone panels can install AXe through Homebrew or
  download the notarized vphone Launchpad. Both panels recheck their setup afterward.
- Phone panels keep the device picker and Refresh together and put Home, Lock and
  Shut down controls below the live screen.
- The Desktop composer shows ChatGPT plan usage for each reported window and links to
  usage settings.
- Answered questions show the question and selected options in the chat, and background
  job results have their own compact row. Unclear answers stay as text.

### Changed

- Desktop Settings moves model and voice setup under Agent → AI. Image and video
  generation tabs are placeholders and do not yet generate media.
- The Desktop navigation rail uses a house icon for Chats.

### Fixed

- The message box keeps what is typed and attached for each chat: another chat shows its
  own unsent text or an empty box, in the Desktop, the web page and the terminal.
- A Desktop chat keeps its scroll position as a long message grows, and follows the end
  again when the reader returns there.
- Desktop AI settings align the Voice cards and fit the category controls in narrow panes.
- Desktop keeps assistant text in order with collapsed activity and leaves retry
  messages visible during a turn.
- Chats make at most one automatic title request after their first turn. A title chosen
  by the user is kept.
- ChatGPT sign-in records cache writes when the provider reports them. OpenAI Responses
  requests also carry a stable prompt cache key for the thread.
- Invalid configuration YAML reports the location and a safe diagnostic without echoing
  arbitrary unknown keys or values.
- Desktop Settings → About me reports whether the profile and snippets are saved, and
  keeps an unsaved profile when the page is reopened. The web page confirms when the
  profile has been saved and reports save errors.

## 0.74.2 - 2026-11-15

### Added

- Plugins may run Xcode's tools (`exec: [xcrun]`) and connect to the Unix sockets of the
  folders they name (`sockets:`), both shown before a plugin is switched on.
- Pictures an MCP tool returns reach the model, checked like any image.
- A picture sent into a chat now shows as a thumbnail in your message; a click opens it
  large over the window, closed by Escape or a click outside. The bytes come from the
  core, by the source's name, never read from a path by the client.

### Fixed

- OpenAI-compatible servers now receive the output budget their model catalogue reports,
  so a server's smaller default does not cut a reasoning model off before its tool call.
- The model's stream is no longer cut by estimating the provider's tokens from byte counts.

- A file or picture sent into a chat is no longer re-sent in full on the next turn when
  a turn that read it ended by failing (such as a ChatGPT stream error), being
  interrupted, or calling tools. A source counts as delivered once any model call of the
  turn took it.
- A tool step's Arguments and Answer can now be selected and copied in part, not only in
  whole through the copy button.
- A used-up ChatGPT plan now says so, instead of "the provider is unavailable" after
  five retries; a chat too long for the model says to compact it.
- The log no longer warns on every ChatGPT answer that it came without a content type.
- A chat scrolled up to read stays where it is when the agent starts a new thought,
  instead of jumping higher.

- The weekly window of a ChatGPT plan now shows in the limits ring: it is read from the
  answer's stream as well, and kept per account rather than per renewed token.

### Changed

- The browser workspace now follows the desktop layout with a navigation rail, a chat list
  and an inspector. On smaller screens, navigation and the inspector open when needed.
- The model menu now shows only the model in use; every other model is chosen under More
  models, where the provider in use opens unfolded and its first six models keep their
  number-key shortcuts.
- The iOS Simulator panel and the agent's `ios_simulator` tool move from the app into the
  plugin ios-simulator, installed from the Workshop. A saved window layout that still
  names the simulator loads without it.

## 0.74.1 - 2026-11-14

### Added

- Plugins can add parts to the desktop window: an icon in the header, the rail or beside
  the message box, or a page under Settings, opening a panel, a bottom panel or a
  window. A part is drawn from a tree of the window's own widgets that the plugin's
  program sends, including a live screen that takes taps and swipes. Pinned parts show
  their icon; the rest are under a Plugins button with search and folding groups, and
  panels open as tabs of one dock, so many plugins stay calm.
- Plugin isolation: every program a plugin runs starts with an empty environment, under
  the system's sandbox, without access to the config folder, other plugins or the
  keychain. It reaches the network only through the core's broker and only to the
  origins its manifest lists; a plugin's own key is put into its requests by the core
  and never seen by the plugin unless it is marked handed. The permissions are shown
  before a plugin is switched on, and an update that asks for more turns it off.
- A plugin store: the core lists the plugins of a signed `index.json` and installs one
  after checking the signature, the package's hash and size, every path in it and that
  its manifest asks for what the list showed. A browser may look but not install.
- A Workshop under Plugins in the desktop app and the terminal (`w` in `/plugins`, or
  `/plugins store`) to install, update and remove plugins of the store in one step.
- The chat shows which model each subagent runs on, in the Subagents window, its chat
  and the terminal's side panel.
- A sound file named in a message (mp3, wav, ogg, flac, m4a) shows as a card that plays
  in the desktop app; the model still gets its path.
- The limits ring for Sign in with ChatGPT: the 5-hour and weekly windows of the plan,
  read from the ChatGPT backend's own headers.
- While the agent works, typing shows the Send button beside a small Stop, so a message
  can join the turn by click as well as by Enter.
- `platforms` and `clients` in `plugin.yml`: the systems a plugin is built for and the
  clients that can draw its parts.

### Changed

- The `secrets` field of `plugin.yml` is now `permissions.keys`, with the origins each
  key may go to. The built-in Telegram plugin asks for api.telegram.org only and is off
  after this update until you switch it on again. On Linux, plugins that need the
  network do not start, since Landlock cannot hold them to the broker.
- Telegram is no longer in the binary: it is a plugin of the store, installed from
  the Workshop (macOS for now). The copy older versions put in the config folder is
  removed at start unless you edited it.

## 0.74.0 - 2026-11-14

### Added

- While Sign in with ChatGPT waits for the browser, Copy URL takes the page to another
  browser; the terminal prints the address too.
- A ring over the context ring shows how much of its rate limits the current model's
  account has used, when the provider reports them.
- In the connect form the fields follow the provider: Sign in with ChatGPT shows under
  OpenAI, and an address is asked only of a custom server.
- More models has a button that asks the providers for their models again.
- The iOS Simulator in the desktop window on macOS: a phone in the header opens it at
  the right edge. It walks through the setup (Xcode, the iOS runtime, a device) and
  downloads the runtime on request. The device is drawn as a phone with its screen kept
  current; a menu at the top chooses another device. A click on the screen is a tap and
  a drag a swipe; buttons under it press home and lock, open Simulator.app and shut the
  device down. Touches and keys go through AXe, a free command line tool the panel says
  how to install. The agent gets an `ios_simulator` tool on macOS: a picture of the
  screen in points, its elements as an accessibility tree, taps, swipes, typing,
  buttons, links and installed apps on the booted device. The tree is cut down to one line
  for each labelled element with the point to tap: a home screen goes from about 400 KB of
  JSON to under 2 KB. The core runs simctl and AXe
  without a shell and names a device only by a UDID that parses as one; the web client
  cannot ask for the simulator. A header that was never reshaped takes the new button.
- A page for the project on GitHub Pages, `site/index.html`, published by its own
  workflow with the readme's screenshots. No scripts or fonts from other hosts.
- The readme shows the three clients, says how a model is connected and how sign-in
  with ChatGPT works, and names a way to say thanks.
- Sign in with ChatGPT: OpenAI connects without an API key. The browser asks the user,
  OpenAI issues this install a client ID of its own, and the plan's models run over the
  Responses API. It is in the provider settings of the desktop window and first in
  `/connect` of the terminal client. The identity token's signature, issuer, audience,
  expiry and nonce are checked; the record is kept where API keys are kept, and its
  rotating refresh token is saved after every renewal and read again before one, so
  the desktop and terminal clients can run side by side. A record that cannot be read
  leaves the other providers working. A new provider kind, `chatgpt`,
  cannot be made from a form or pointed at another address. New direct dependency:
  `aws-lc-rs`, already in the tree under rustls.

### Changed

- The crates are laid out by role: `projects/server` (was `web`), `projects/clients/`
  `terminal`, `desktop` and `browser` (were `tui`, `gui` and `web-ui`),
  `projects/plugins/telegram` (was `external/telegram`), and `projects/evals` with its
  tasks. The crates are named after their places (`dusk_server`, `dusk_terminal`,
  `dusk_desktop`, `dusk_browser`); the programs keep their names.
- Inside the crates, each file has one reason to change and each module a documented
  door: the core's helpers without a domain went to the domains that use them, the
  thread's runtime is one `runtime/thread` module, large files (the desktop's chat
  messages, composer and workspace, the terminal's actions and sidebar, the core's
  sources and platforms) became directories, and the Telegram bot is grouped by feature
  rather than by layer. `scripts/structure-map.sh` regenerates the map in
  `docs/structure.md`.
- Logic the clients each wrote for themselves has one home: schedule text is parsed in
  the protocol, one WAV encoder serves the desktop and the browser, the core reads the
  terminal's git line and decides what an uninstall removes, and the tool and agent
  state the desktop and the browser both show is shared.
- A temporary chat is marked by a speech bubble drawn in dashes, the sign most apps use
  for it, in place of the hourglass.

### Fixed

- A turn whose model call failed showed as finished with no word of why; it now says
  the error. Behind one such case, ChatGPT answers that are not marked as an event stream
  are read as one, and a JSON answer gives the server's own message.
- Sign in with ChatGPT refused an identity whose audience lists this app among others
  without naming an authorized party; the check now follows OpenID Connect, and a refusal
  logs the audience it saw.
- The iOS Simulator panel was slow and its screen took no clicks: frames now come as a
  stream from AXe, a click on the screen is a tap and a drag a swipe, and a device that
  is booting is waited for instead of failing with "Error creating the image".
- Web: a turn that only thought and answered, with no tool, drew its "Worked for" line
  twice and never showed the answer. The line's fold and the answer had the same key in
  the list, since the fold began with the answer's own thinking.
- Web: signing in again no longer leaves the earlier stream to the core open beside the
  new one.

## 0.73.5 - 2026-11-13

### Added

- GUI: the first start after an update opens a window that says what the update
  brought: how many things are new, changed and fixed, and each of them, read from the
  changelog built into the program. It shows once for a version.
- The web client can be opened to other devices: `duskcode --web --global`, or the
  "Other devices" switch beside Web access in the desktop window. The address shown is
  then the machine's address on its network. A server that listens on every address
  now takes a request addressed to any of the machine's addresses written as a number;
  a request for a name is still refused unless that name was allowed, so DNS rebinding
  stays closed. The traffic is not encrypted, and both clients say so.

### Fixed

- Releases for macOS: the terminal client is signed by the same certificate as the
  desktop app, when the repository holds one. Without it both are signed ad hoc and
  macOS asks for keychain access again after every update; the release job now says so.
- An agent or skill whose front matter is not valid YAML says why, and names the usual
  cause: a value that holds a colon and a space without quotes.
- GUI: the header's sky stays up while subagents of the chat still work after its turn.
- GUI: the subagents window no longer opens with its close button drawn as hovered.

### Changed

- TUI: a sky over the thread. A few stars stand on the header's rows and above the
  horizon of a new thread; they twinkle while a turn runs, when now and then one falls,
  and stand still otherwise, so an idle terminal is not redrawn.
- TUI: the rail reads as a dashboard. The model and its mode sit on a card edged in the
  mode's colour, each section starts under a hairline, the context gauge warms toward
  its end and marks where compaction starts, and a task shows how far it is as a bar.
- TUI: a step carries the mark of its kind: a prompt for a command, lines for reading,
  plus and minus for an edit, and so on. Its colour still says how the step stands.
- GUI: small falling stars are short white scratches that fall at any lean, as the first
  ones did, only smooth. The great flaming one stays rare.

## 0.73.4 - 2026-11-13

### Added

- A file open in the desktop window can be changed and saved. The core writes it whole and
  in one step, only inside a saved project or the chat folders, keeps its permissions, and
  refuses the save when the file changed on disk since it was opened. Browsers cannot
  write files this way.
- Terminals in the desktop window: the user's own login shell on a pseudo-terminal the
  core runs, started only inside a saved project or the workspace. A terminal belongs to
  the client that opened it and ends with it; the agents cannot reach it, nothing typed or
  printed is stored or logged, and browsers are refused. New dependency: `portable-pty`.
- GUI: the terminal is a panel under the chat with tabs, opened from the rail or with
  cmd-J; the file page saves with cmd-S and warns before unsaved text is dropped. New
  dependency: `alacritty_terminal`.

- Temporary chats: a chat that is never written to disk. The core keeps it in a database
  in memory, its files and artifacts in a private folder of the system's temporary
  folder, and it writes no memory; all of it is gone when the core stops, and a folder a
  crash left is removed at the next start. It is listed while it lives, is not found by
  the search and is in no backup. An hourglass beside New chat in the desktop window,
  `/temp` in every client, a button in the browser. Sounds made by reading aloud are
  still kept among the stored artifacts.
- Search in what was said: the core finds messages of any chat by their text, and the
  desktop search window lists them under the chats; a found message opens its chat at
  that message. Cmd-F opens the same window as Cmd-K.
- GUI: a background job opens in a window with its whole command, how long it runs, its
  output so far and Cancel; the agent is told the job was cancelled.
- GUI: a copy button on every kind of message, the folded ones too: thoughts, reports,
  a step's arguments and answer, commands, and a subagent's chat.
- GUI: a switch for the fireflies under Appearance.

### Changed

- Several questions asked in a row wait in a queue in every client and are answered by
  one message; before, the second took the place of the first.
- GUI: the settings menu is grouped as Agent, Window, Data and System, and the context
  window stands on the Model page with the size in force.
- GUI: the todo list is cards with a progress line and the item in work lit; a loaded
  skill shows by its name among the steps; More models has no heading of its own beside
  the menu.

- GUI: the falling star is one smooth stroke of light on a shallow path, white at the
  head and blue behind, gone in a quarter of a second; one in a few crosses the whole
  sky. It has the shape of a flame: a drop with a rounded nose that narrows without a
  waist into the thin trail, white-hot inside and blue at the skin.
- GUI: small falling stars are the usual ones again; a great one is rare, crosses the
  whole sky in an instant and leaves its trail hanging for a moment before it goes out.
- GUI: an hourglass in the rail starts a temporary chat.
- GUI: rings go out from the microphone while it records.
- GUI: the arbiter window anew: the agents as a tree with their roles, the arbiter's
  state as a mark over one plate of counts, and what passed as a timeline in plain
  words with the time since.
- GUI: Quiet's moon is a crescent, a disc covered by a shadow of its own size.

### Fixed

- A model whose provider did not answer at the start stayed at the unknown window of
  128 000 tokens until it was chosen again. The start asks again, and any catalogue read
  later fills the window in.
- GUI: a message picked in the chat's list of messages is shown also when the chat
  stood at its end; before, the list stayed where it was.
- GUI: one zone of subagents takes the whole window instead of half of it, and a long
  brief no longer runs down the row.

## 0.73.3 - 2026-11-13

### Added

- A provider can be switched off in the model settings of every client: it keeps its key
  but is not asked, its models are not offered and discovery skips it. The config says
  `enabled: false` on it. The provider of the chosen model cannot be switched off.
- Google AI as a kind of provider (`kind: google`): the Gemini API with its own model
  catalogue, streamed answers, thought summaries, function calls and picture input.
- The model settings of every client show a provider's rate limits when its answers
  report them (OpenAI-compatible `x-ratelimit-*` and Anthropic `anthropic-ratelimit-*`
  headers): requests and tokens left of the limit, and when they are full again. Read off
  the answers that come anyway and kept in memory only.
- GUI: slash commands in the message box. Typing `/` lists them, Tab or a click completes
  one; commands that only show something open the window's own place for it.
- GUI: a new chat opens on a line in a warm serif that changes with the time of day.
- `domain-structure` skill: laying out and auditing any codebase as domains with front
  doors and one reason to change per file; `docs/structure-audit.md` lists what here does
  not fit yet.
- GUI: a Sources module in the side panel lists what is attached to the chat; each
  source goes to the model once, and a switch on it sends it with every request.
- GUI: a falling star crosses the header's sky now and then, and mist rises at the foot
  of a window left alone for a few minutes; a click or a key clears it. Appearance has a
  switch for each.

- GUI: a long unfolded block (a turn's activity, thinking, a step, a run of steps) ends
  with its heading again, so it folds from where the reading ended.
- GUI: a firefly glows over the message box for each subagent at work; a turn that runs
  past sunset sees the header's glow go on into a deep blue night; a turn that ends
  while the mist stands lifts it with a warm light along the foot of the window.
- GUI: Memory and context has the context window and the sizes of the memory and of the
  work history.

- GUI: a step's icon says what it is: the terminal, a file, a search, an edit, the web,
  another agent, a connector's tool; thinking and reports have their own. Its color says
  how it stands.
- GUI: the context ring breathes once the context is more than 85% full.
- GUI: a subagent's chat shows its task and reports as markdown, its thinking folded, its
  errors apart, and who it is at the top; one agent can be stopped from its row or its
  chat, and finished ones cleared from the list, one by one or all at once.

### Changed

- The context report and a thread's `Tokens` events count with the same tools and model,
  so Statistics and the ring by the message box agree; Statistics follows the turn.
- GUI: the quiet mode's moon is filled while it is on; Connectors stands above Artifacts
  in the rail; the sky's stars are soft points with short rays and a rare tinted one;
  More models names each provider in bold and folds it.
- GUI, Dusk: a chosen value in a row of choices is tinted with the accent instead of
  filled with it; the settings page is wider and stands in the middle; the frame is a
  step lighter and the quiet text a step brighter; the message box lights up a little
  while it is written in.

### Fixed

- GUI: the wheel over the font list in Appearance scrolls the list, not the page.
- GUI: a long last answer can be scrolled down again after scrolling up in it.
- GUI: background jobs show in the Jobs module as they start and end.

## 0.73.2 - 2026-11-12

### Added

- Desktop: while a turn runs, the header carries a faint sky that drifts from violet to a
  sunset orange as the turn goes on, and a star lights up once when it ends. Each turn
  says what it spent, tokens and cost, marked when it was more than twice the chat's
  usual. A moon on the rail turns on quiet mode: only the chat and its box, the header
  thinned to a line. A "while you were away" card lists the scheduled tasks that ran
  since the last look, each with a way to its chat. The subagents window leads with each
  agent's task, then what it does now in words, its steps and time, and its last remark.
- Stars come out in the header's sky one by one as a turn runs on, each twinkling on its
  own beat; Appearance can switch the sky off. The rail, the header's tools and the parts
  around the message box are drawn from one layout map, which `gui.json` may override to
  reorder or trim them.

### Changed

- A scheduled task can name its model; the desktop editor's lists keep their clicks
  instead of closing the window. While a turn runs, what the agent says stays in sight
  and only its steps fold; once it is over, everything but its answer folds, in every
  client, and says what each tool did in plain words, work for agents in the
  accent. Desktop composer: attach and access inside the box with the microphone as
  large as Send, the mode and the model under it, the context as a percentage beside it
  with the counts on hover. Answers read as text, their tools on hover; the review button
  shows the git mark; menus show which row is under the pointer; the side panel is
  narrower with inset rules and larger headers; the wordmark sits over the sidebar; the
  rail previews a place only while the sidebar is hidden; Settings, Chat opens the mode
  list; text defaults to 16 px. The composer stands between two columns of one width,
  the message history on the left and the context ring with its share on the right, level
  with the box's buttons; the microphone is a plain icon. A New chat above the projects
  starts one that belongs to none.
- Grid and motion: every size in the desktop app comes from one scale on a 4 px grid
  (controls 32, rows 36, bars 52, icons 16 and 20); menus and windows rise into place in
  160 ms, folds slide open in 180 ms. The web client takes the same grid and motion as
  CSS variables, honours reduced motion, and gets the desktop composer: access inside the
  box, mode and a short model name under it, the context as a ring with its share.

## 0.73.1 - 2026-11-12

### Fixed

- The desktop app shows the agent's own cursor where it clicks: run as the cursor helper,
  the app now becomes the helper instead of opening a second window.

### Added

- Terminal: /schedules lists the scheduled tasks to run now, switch or remove, and
  /schedule daily 09:00 <prompt> (or weekdays, weekends, weekly mon 09:00, every 2h,
  once 14:30) adds one in this folder's project. The model list selects providers too:
  c connects one, r checks again, d twice removes it; Settings, models opens it. The
  footer shows how long the turn has run, and the chat says how long it took.
- Web client sends pictures: picked, pasted or dropped, shown as thumbnails until sent.
  The core keeps a PNG or JPEG of up to 6 MiB a client sends as bytes among the chat's
  sources. The web transcript folds each turn's steps into one line that says how long
  the agent worked, as the desktop app does.
- Scheduled tasks: a prompt the core sends to a new chat of a saved project once, every
  so many minutes or hours, every day, on weekdays or weekends, every week or on chosen
  days. The desktop app lists them on a page of their own with Run now, a switch and an
  editor, and so does the web client; a run nobody watches goes on to the end of its turn.
  Protocol version 10.

### Changed

- Desktop chrome: a header across the whole window holds, over the rail and sidebar,
  their switches and Back and Forward, the chat's title past a thin rule. The rail is a
  shade darker than the sidebar, the sidebar is a card with one rounded corner, and the
  wordmark made room for the controls.
- The side panel lists screenshots as rows with a small thumbnail, the first five with
  "View all" for the rest. Click and scroll tools tell the model to take the user's own
  pointer only when the user asked for it.
- Desktop: a wider rail with larger icons that can itself be hidden; resting on its Chats
  or Scheduled icon shows that place beside it, a click opens it. The top bar has Back and
  Forward through the places visited, the chat's project on hover of its folder, and a
  "..." with the chat's menu, which can also schedule a task. The work area is one rounded
  sheet, the user's messages carry a light accent, and each turn folds its steps, thinking
  and passing remarks into one row that says how long the agent worked.
- Updates page installs a newer desktop app in place and offers the restart into it,
  instead of opening the release page. Releases are signed by one certificate when the
  release secrets hold it, so macOS keeps permissions and keychain access across
  versions; an app signed that way takes only an update signed by the same certificate.
- Web client builds install `wasm-bindgen-cli` from source, so Linux runners with an
  older glibc build it too.
- Desktop layout: a thin rail at the left edge holds the places of the app, the sidebar
  holds only projects and chats, a 52 px bar runs across the top to the right edge with
  the side panel under it, both side columns slide open and closed, and the side
  panel's foot (project, folder, branch, model, mode) starts folded behind an arrow.
- Desktop and web look: a deeper Dusk palette, settings grouped on cards as macOS lists
  them, controls at least 32 px (steppers, switches, buttons), the web address in a
  copy field that never leaves its card, System usage as tiles, and clearer composer
  controls with menu carets and the model's name.
- Desktop chat groups each turn's tool calls and reasoning under a collapsed row labeled
  with the latest action. Assistant messages and prompts stay visible.
- The composer has a clearer message history button, and the Subagents panel fits
  smaller windows and returns keyboard focus to its button on close.

## 0.73.0 - 2026-11-11

### Added

- The web client: the chats, projects, files, review, connectors (MCP, skills, plugins,
  tools, agents, voice) and settings of the desktop app in a browser, written in Rust with
  Leptos and built with trunk (`scripts/build-web.sh`). `duskcode --web [--port N]` (default 8080) serves it
  beside the terminal client, and Settings > Advanced > Web access does the same from the
  desktop app. It listens on 127.0.0.1; the address printed once carries a token of this run
  that is traded for a session cookie. See `docs/web.md`.
- One core, several clients: the web, the desktop and the terminal clients can be attached to
  the same running core and see the same chats live. A chat closes only when the last client
  that opened it leaves it.
- Protocol: `RequestFrame` and `ServerFrame` carry requests, responses, events and status
  over a message stream; `Status.workspace_dir` says where a chat without a project works
  (still protocol 9).

### Changed

- Desktop chat gives tool actions and their status a clearer, more compact layout.
- Message history shows the current position and lists sent messages without background job
  results.
- The Models menu highlights the current model, shows full names on hover and adapts its
  submenus to the space beside the composer.

## 0.72.7 - 2026-11-11 (pre-release)

### Added

- Voice: speech models that run on this machine, installed with one click. On Apple Silicon:
  Qwen3-ASR, Whisper large-v3-turbo (recognition), Qwen3-TTS and VoxCPM2 (reading aloud) on
  the GPU with MLX, and Kokoro 82M; elsewhere Whisper and Kokoro on the CPU. The app asks `uv`
  for a Python environment under `~/.local/share/duskcode/voice/`, installs the pinned
  packages, downloads the weights (with the Hugging Face token, if set), starts
  `resources/voice/server.py` on a loopback port behind a token made for each run, points the
  speech settings at it, and starts it again with the app. Remove deletes the model and what
  it downloaded. `uv` must be installed; the page says so (protocol 8).

### Changed

- The Voice shelf follows the style of Settings: cards, large labeled fields, tiles.
- Reading aloud asks the server for wav, not mp3: any server of the audio API can make it.

## 0.72.6 - 2026-11-11 (pre-release)

### Changed

- Desktop composer menus (model, mode, access) and the queue follow one keyboard and visual
  rhythm; the connectors graph and cards are tidier.
- The artifacts gallery shows one entry per managed image with a bounded thumbnail; file
  actions still use the original. Outputs carry a preview (`OutputPreview`, optional field).

## 0.72.5 - 2026-11-11 (pre-release)

### Changed

- README: a section on where keys and tokens are kept, what leaves the machine, and how to
  build the project yourself.
- Desktop settings give the Hugging Face token, credentials, profile, snippets, themes and
  fonts clearer layouts and larger controls while keeping the Dusk palette.
- macOS window sessions capture only the selected window, including when another window
  covers it. Regions and click coordinates stay tied to the selected window.
- Subagent foxes stay in place as their eyes and tools animate. Completion and error effects
  play once, and tool details stay inside the sprite.

## 0.72.4 - 2026-11-11 (pre-release)

### Added

- The desktop client ships for Linux as an AppImage, for amd64 and arm64, built by the release
  workflow; `install-gui.sh` installs it. The window's libraries are the machine's own.
- Settings, Model: a larger connect card with the kinds as tiles, labeled fields and a Check
  connection button that asks the server for its models without saving; each saved provider has
  Check, Reconnect (anew, with a new key if one is typed) and Remove, and the list has Check
  all (protocol 7).

### Changed

- The programs find their resources in `share/duskcode/resources` beside `bin` on Linux, as
  they do inside the app on macOS.

### Fixed

- The keychain asked for the password for each key at every start, and again after an update:
  every secret was its own item. All secrets are now one item, read once per run; the old items
  move into it the first time and are deleted.
- Cmd+Q did nothing in the desktop client; it quits now, and the application menu says so.

## 0.72.3 - 2026-11-11

Pre-release: speech through any OpenAI-compatible server, and the whole code tree laid out
by domain.

### Added

- Voice: speech through any server that speaks the OpenAI audio API, a hosted account or a model
  run on this machine. Connectors, Voice sets the recognition and the synthesis server (keys in
  the keychain, protocol 6). A microphone button beside Models dictates into the message box,
  cut at pauses and sent piece by piece; a Listen button under each answer reads it aloud and
  plays it. Downloading models from Hugging Face and running them inside the app are not done.

### Changed

- gui: a new app icon, 1024 px with transparent corners.
- The code is laid out by domain, with no change in behavior: the protocol is ten domains with
  submodules, the core's secrets, voice, client, runtime, agent and config are directory
  modules, the GUI is pages, columns, ui and platform, and the biggest TUI files are split by
  what they draw. See docs/structure.md.

## 0.72.2 - 2026-11-11

Pre-release: secrets in the keychain, sound cards, self-update, uninstall and the new composer.

### Added

- `display_audio`: the agent can put a sound in the chat as a card with a play button, a bar
  that takes a click to jump, the time and a menu for the file. MP3, WAV, OGG, FLAC and M4A, up
  to 32 MB, recognized by their first bytes. The picture record `ImageArtifact` is now `Card`
  and carries a kind and a duration; old records read as pictures. Telegram gets no sounds yet.
- Secrets in the system keychain (macOS Keychain, Secret Service, Credential Manager). Provider
  API keys move out of config.yml on the first start and are read back into memory; if the
  keychain refuses, they stay in the file. Settings, Secrets lists what is set, never a
  value, and keeps the Hugging Face token (protocol 5). `duskcode remove` clears the
  keychain entries; a /migrate archive no longer carries the keys.
- gui: the desktop app finds a newer release, downloads its disk image in the background,
  checks it against GitHub's digest, swaps the app bundle in place and offers "Restart to
  update". It never gets the quarantine mark, so macOS does not ask again.
- gui: Settings, Advanced, Remove duskcode: three steps and a typed word, then
  `duskcode remove --yes` runs in the background after the window closes. Chat files in
  ~/Documents/duskcode stay unless asked for.
- gui: a single Remove all button for the connected providers (protocol 4).
- gui: files and pictures dropped on the chat go with the next message; attachments show as a
  row of thumbnails above the text that scrolls sideways.
- install-gui.sh on a Mac installs the released app with curl, without the quarantine mark.

### Changed

- gui: the composer is one card: the text across its whole width, and a row below with
  the mode, the access, the context meter, a Models button and Send. The Models button opens
  the models and the effort upward. Headers of the side column have icons.

### Fixed

- A provider connected in the desktop app answered 401 when its pasted key carried a
  trailing newline or space; the core now trims the key.

## 0.72.1 - 2026-11-10

Pre-release: GUI work since 0.72.0.

### Changed

- gui: copy and go-back buttons on your messages (going back asks first and erases the message
  and all after it); a Stop button while subagents work; Back in a subagent's chat; the
  subagent fox stands centered; Run on a shell block starts at once and shows its output in
  the chat under a filling bar; artifacts are rounded square tiles with a right-click menu.

## 0.72.0 - 2026-11-10

Full release after an end-to-end run on qwen3.8-flash (6 tasks, 2 runs each: 8 of 12 passed, 0.6
tool errors a run, no regression against the earlier run of 7 of 12).

### Changed

- Subagents in both clients from one source: the kind of work a role belongs to (engineering,
  security, testing and review, infrastructure, general) and the word for what an agent does
  now (thinking, writing, searching, reading, planning, running) are decided in
  `dusk_protocol::agent`, not in a client. The GUI stage and the TUI side card both group by
  them; the TUI card also shows the action word while an agent works.
- GUI: the subagents' figure is a fox, the animal of the dusk, down to the chest and as simple as
  8-bit gets: 16 by 16 cells, symmetric by construction, two ears, a pointed face with a small
  cream muzzle. It thinks with eyes turned up and dots that fill, writes with a pencil, hammers
  for a command, holds a lens for a search and a page for a read, closes its eyes with sparks when
  done, and is dizzy under stars when it failed.
- GUI Connectors: a title and a line about the page, the shelves as one segmented control with
  the search on the same row, cards on the type scale with rounder corners, empty shelves say
  what to do, the Agents shelf shows its trail only once an agent is entered, and the window of
  a skill lines its facts up in one column and reads at the interface's size.
- Rules about running commands, reading files, asking agents, asking the user and the task
  board are in each tool's description instead of the MAIN prompt (about 160 tokens fewer
  per request); no measurable change in the evals.
- GUI menus and windows: the search window shows the source of a chat as quiet text, not a chip,
  and asks for a title; the chat menu sets Delete apart; the effort menu uses the same text size
  as the menu it opens from.
- GUI: the subagents moved out of the right column to a button beside the message box: the
  figure of the agent at work (or the latest), a count, a ring in the signal color while any
  works. It opens a stage with a zone for each kind of work (engineering, security, testing and
  review, infrastructure, general); every agent is its 8-bit figure with a bubble for what it
  does now: thinking (breathing), the tool it runs, writing, done, failed. The screenshot
  script can stage agents (`fake=agents`, `modal=agents`).
- GUI chat: answers have a taller line, the type scale is used all through, the model in the bar
  is shown without its provider and cut to a length the bar holds (the full name in the tip), a
  command waiting for approval is shown as code.
- GUI design system (`ui.rs`): one type scale in rems (meta, small, body, title, group name), a
  4 px spacing grid, three motion times, and shared pieces: group names, page titles, a turning
  ring for every wait, empty states with an icon and a next step. Applied to the sidebar,
  module headers, settings (each page has a title and a line saying what it is for), the review
  and the connector tabs. The steps of a chat run sit on a rail, the running one in the
  signal color and the finished ones receding. Chat source is quiet text, none for the GUI.
  Pages about the app itself (settings, connectors, artifacts) use the full width: the side
  column shows only with a chat, the review or a file.
- GUI, from a pass over every page in pictures: card descriptions end in an ellipsis instead of
  being cut mid-letter; the "+N" of an agent's links is no longer cut off; the Changes module
  has no second "Changes" heading; the context legend uses six fixed hues, so "tools" and
  "tool results" no longer look alike; the Model page's section labels line up with their
  rows; font rows have one height; the hunk header in the review has room around it.
- GUI: code in the file viewer had the library's light-theme colors, so names were dark blue
  on a dark page; each theme now has its own syntax colors from its palette.
- GUI: the repository was read only while the Changes module was open, so a folded one left the
  footer saying "no repository" and hid the module; it is read whenever a project is chosen.
- GUI: the tint of added and removed lines in the review spans the whole row.
- GUI polish: tooltips on every icon-only button, counts in the singular when they are one
  ("1 tool", "1 line"), the approval mode shown by name ("full access", not "fullaccess"), and
  the composer menus and the message list fade in over 140 ms.
- Compaction sends the thread's tools, project text and cache key, so its request reads the
  cached prefix instead of the whole context cold.
- The log has a `model call` line with prompt, cached, written and completion tokens, and a
  `prompt cache dropped` warning when less than half of the last prompt came from the cache.
- No count limits on tools: a turn is no longer cut after 150 steps, one answer may call any
  number of tools, and an MCP server's tools are no longer cut at 128. The user's stop and
  context compaction end a long run.

### Added

- GUI keyboard: shortcuts for a new chat (⌘N), finding a chat (⌘K), settings (⌘,), the sidebar
  (⌘B) and the side panel (⌘⌥B), Ctrl instead of ⌘ off a Mac; they are listed on a new Keyboard
  settings page. Escape closes what is on top, one thing a press: a window, a menu, the review;
  with nothing open it leaves the message box, and then Tab and Shift+Tab walk the rows. A row
  in focus has a ring in the accent color, and Enter or Space presses it.
- `--features screenshot` for the GUI (development only): the window follows a script and
  saves PNG pictures of its pages, drawn in memory. See docs/gui-screenshots.md. It makes the
  lockfile list 26 more crates (gpui's test support); none is built without the feature, and
  `cargo audit` shows no new advisory.
- GUI: a path in a code span of a chat message, such as `src/main.rs:42`, opens the file
  viewer at that line; only relative paths in file-name characters are linked. On the review
  page Up and Down choose the file and Escape goes back.
- GUI: a file viewer in the middle column, read-only, with line numbers, syntax colors,
  folding and search. Opened from the Files module and from the review page. It adds the
  `syntect` highlighter of the UI kit (new crates: syntect, two-face, fancy-regex, bincode;
  `cargo audit` lists bincode as unmaintained, no new vulnerability).
- Review of changes: the Changes module shows the lines added and removed, and opens a page
  with each file's diff (line numbers, green, red and grey lines). TUI: `/diff`. The core
  answers `Diff` for a project and for a chat's own folder, with the totals in `GitInfo`.
- A call repeated three times with the same result gets a note to change course; it stands
  in for the removed step cap.
- `duskcode run "prompt"`: one prompt in a new chat, the answer on stdout, progress on stderr.
  `--json` prints the answer with tokens, calls and tool counts; `--access`, `--project`,
  `--timeout` and `-` for a prompt from stdin. Approvals are denied unless `--access`
  allows them, questions get a note that nobody is there; exit 1 on failure or timeout.
- GUI: what a subagent reports back is a folded card on the agent's side of the chat,
  with its name and first line, instead of a bubble that looked like the user's message.
- The files a chat's commands changed in the project are kept per chat: the core compares
  git's list of changes around each foreground command. GUI: a "Touched" module in the
  right column; TUI: `/files`.
- TUI: `/me` edits what `@me` says about you and `/snippet name` writes a snippet for
  `@name`, in the same editor as pasted text; empty text removes a snippet.

- Providers: the GUI's Model page lists the connected providers, each with what it
  answered and a Remove button, and connects another from a form; the TUI has
  `/disconnect name`. The provider of the chosen model stays until another model is
  chosen.

- Notifications reach the system's own area: the TUI and the GUI post a notice when
  a chat finishes, fails, asks a question or waits for approval and the terminal or
  window is not in front, with the sound where it is on (macOS Notification Center,
  `notify-send` on Linux). The TUI now tracks whether its terminal is in front.

- GUI: the right column is calmer. At first start only the plan, the todo and the
  agents are open, a folded module shows a few words of its state in its header, and
  which modules are folded is kept between runs.

- GUI: the options of a question from the agent are numbered cards, the chosen one
  outlined.

- Project variables: the GUI project form sets environment variables, such as API
  tokens, for the commands that run in the project's folder, foreground or in the
  background. Values are write-only, kept in the core's database, and masked in
  everything a command prints, also at the point where long output is cut. Names that
  change how programs load (`PATH`, `LD_*`, `DYLD_*`, `BASH_ENV`, `IFS`, `SHELL`, `ENV`,
  `NODE_OPTIONS`) are refused. On Linux the sandbox cannot yet hide the database from a
  command.

- The chat's pinned plan is shared: the model keeps it with `plan_edit`, and the user
  reads and rewrites the same Markdown in the GUI's Plan module (also from the + menu)
  or with `/plan` in the TUI. It comes back with every message; saving empty text
  removes it.

- TUI: `/access` sets the access mode of the chat (ask, sandbox, arbiter, full, or back
  to the default), and a "version control" page in the settings edits the branch prefix.
- GUI: the name in the sidebar reads Duskcode.

### Fixed

- GUI: the menu of a chat (right click) and the menu of the project path in the right column
  stopped the window with a panic, "hover style already set": a row of a menu was given its
  pointer color twice. Menu rows now come from `widgets::menu_item`.

- GUI: menus and lists that open over the page (the message navigator, the model,
  mode, access and attach menus, the mention list, the folder menu) are painted above
  everything, so the text and buttons beside them no longer show through, and they
  stop the mouse from reaching what is under them.

## 0.71.2 - 2026-11-10

### Added

- GUI: system notifications when a chat finishes, fails or asks while the window is in
  the background; a pasted screenshot becomes an attachment; a part of the context
  unfolds to what it is made of; digits 1-6 pick a model in the model menu.
- MCP servers take an `icon:`, a picture in `~/.config/duskcode/icons/`, shown on their
  card.
- `@me` and `@name` in a message: the profile (who you are, files marked to send) and
  the user's snippets become the chat's sources when it is sent; `@` completes in the
  TUI and GUI, and GUI Settings > About me edits both.
- macOS releases carry the desktop client as Duskcode.app in a disk image, with the
  resources of its version inside the bundle, so it runs on a Mac with nothing else
  installed (`scripts/package-macos.sh`, signed ad hoc).
- The desktop client keeps messages written while the agent works above the box and
  sends them when the turn ends; it shows tokens per second and its icon on a bare
  binary.
- The cost of a chat, as the provider reports it or from a `prices` list per model in
  the provider's config, shown next to the call count; never guessed. Providers that
  tell the balance to a plain key (DeepSeek, Kimi, OpenRouter, and LiteLLM with
  `balance: litellm`) show it in the model list.
- Desktop columns and settings: the duskcode name at the top, a breathing dot on
  chats at work, a fade when a chat is deleted, a chat menu that opens upward near
  the bottom and never clicks through, delete all artifacts shown, Statistics with
  context and activity, a folder menu (show, open repo, terminal, copy path),
  Notifications and Version control pages, a dev update switch and a "new release!"
  label, and a round button that scrolls the chat to its newest message.
- Desktop subagents: a button by the message box with a lit dot while any works opens
  them by role, each with a small 8-bit figure that thinks, walks, hammers, rests or
  fails; rows show name, role, state and run time on two lines; marks add
  spirographs, Maurer roses and superformula shapes. The arbiter window belongs to
  its chat, turns slowly and sends a resonant wave through its sphere at each request
  and answer; no window over the app passes the mouse or the wheel to what is behind.
- A command the agent runs can be sent to the background while it runs (Ctrl+B in the
  terminal, "To background" in the desktop client): the agent goes on and gets the
  result when the command ends. Background jobs now keep the start and the end of
  their output.
- Desktop chat: Copy and Run on code blocks (Run asks, runs in the chat's folder as
  its tools would and puts the output in the message box), a copy button on answers,
  selectable messages, pictures that open large, screenshots in a right column module,
  long pastes as chips kept as files, attachments above the box, and the chat's own
  access mode under it.
- Per-chat access modes, version control and notification settings, name_session and
  plan_edit tools, a per-item context breakdown with use counts (core).

### Changed

- Agents spend fewer steps and tokens: files are read a window at a time, commands keep
  the end of their output, subagents no longer report phases by hand, and the prompts
  ask for more work per step.
- `write_file`, `edit_file` and `delete_file` are gone: files change through
  `run_command`, which the sandbox confines to the same folders. A skill saved by a
  command still gets its notice. The desktop client's per-chat Outputs module went with
  them.
- `run_command` keeps the folder a command ended in for the next call (back to the
  project when it left it), takes the user's shell PATH, so an app started from the Dock
  finds cargo and the rest, waits 120 seconds by default, and takes a short description
  the clients show.
- Requests that fail without a clear cause are tried again, up to six times, with
  growing pauses and the provider's retry-after.
- DeepSeek cache hits are counted.
- Agents think once, then act: the first step of a turn and a step after a failed
  tool reason at the effort set, the steps that carry out the plan at a light effort,
  and the prompts ask for one plan and then tool calls, reasoning again only when a
  result surprises.
- A mode switch applies from the next turn with that mode's prompt, not only after a
  compaction. OpenAI requests carry a cache key per thread. A provider can be held to
  `requests_per_minute`.
- The terminal client keeps a subagent's state and a tool's status in view on narrow
  rows, wraps a long typed answer to a question, and with effort off says "reading"
  with the pace in tokens per second.

## 0.71.1 - 2026-11-05

### Added

- The desktop client's arbiter window: the chat's agents, what passed between them,
  the approval requests and the arbiter's answers, around a sphere that stirs at each
  answer.
- Subagent chats open to read, live while they work; pictures show as cards with
  their title and description; the version in the corner opens the updates.

### Changed

- Long chats scroll smoothly: only the messages in sight are drawn.
- The message navigator is four ticks by the composer and opens over the chat.
- The sidebar folds into a narrow rail of icons.

## 0.71.0 - 2026-11-05

### Added

- The desktop client, duskcode-gui, a binary of its own, so a server installs only the
  terminal client. Projects with their chats, pinned and recent chats, search, chat
  rename and delete; the chat with markdown, links, pictures and media cards, folded
  agent steps, approvals and questions, attachments and a message navigator; model,
  effort and mode menus with a context ring; connectors with details and per-tool
  switches for MCP servers, skills, plugins, built-in tools and the agents by level;
  artifacts by kind with a viewer; the chat's environment, context, activity, outputs,
  changes, files, todo, agents and jobs on the right; settings with themes, fonts,
  limits, updates and system usage.
- Projects in the core: named folders with their git state and files, shared by
  every client; chats can be renamed and deleted for good.
- install.sh asks for the terminal client, the desktop client or both, and
  scripts/install-gui.sh installs or updates the desktop client.

### Changed

- A provider may use plain HTTP to a private network address, and to any host with
  `allow_http: true`.
- A model the provider does not list can be chosen by name, also with
  `/model provider/name`.
- An older build opens a database a newer build added tables to.

## 0.70.6 - 2026-11-04

### Added

- Computer use on macOS can work in one app's window: the window is chosen once, its
  screenshots and clicks stay inside it even when another app covers it, and the
  window list, capture and control are approved apart.
- A click in a window session shows the agent's cursor where it presses.

### Fixed

- A revoked Accessibility permission is asked for again, and a click that finds no
  control inside the app's visible window retries before it fails, with a clearer error.

### Changed

- More of the code is grouped around types with methods: the archive code in one
  folder, the input, transcript and settings views, and the shipped-file sync. Behaviour
  is the same.

## 0.70.5 - 2026-11-04

### Added

- A plugin's secret settings, such as the Telegram token, are entered in `/plugins` with
  s, in a masked field. They are kept in memory for the session and never reach the
  config file.
- The idle scenes are drawn with block, braille or ascii glyphs instead of one dot per
  cell, which is finer on a terminal. The aurora cabin is larger and the knight's woods
  have leafy crowns.

### Fixed

- Unpacking an update no longer depends on the archive's file times, and when `tar`
  fails its message is shown.

### Changed

- The code is regrouped around types with methods: one file per computer tool, a
  `Desktop` type for the macOS and Linux backends, `Modes`, `ThreadSources`, `Sidebar`
  and a separate mouse module. Behaviour is the same.

## 0.70.4 - 2026-11-04

### Fixed

- 0.70.2 could not update to 0.70.3, as it wanted a resource file 0.70.3 dropped. The
  file is back for it, and an update no longer holds a newer version to the running
  build's list of files.
- y copies what the update window says, an error included.

## 0.70.3 - 2026-11-04

### Added

- Computer use on Linux: X11 through xdotool with maim, scrot or import, Wayland through
  ydotool with grim, gnome-screenshot or spectacle. A missing program is named.
- On macOS a click presses the control through Accessibility and leaves the user's
  pointer alone; clicking with the real pointer, and scrolling, take mode system and a
  yes of their own.
- The agent's cursor glides to each point and hides after ten seconds at rest.
- `display_image` shows a file or an earlier screenshot as well as a public URL, and
  the Telegram plugin sends such cards to the owner as photos.
- Hovering a message shows when it came, under its buttons.
- A goal's proposed criteria are approved or sent back from buttons, in the TUI and in
  Telegram, instead of `/goal approve` with a revision copied by hand.

### Changed

- The goal bar shows approve and change for a draft, resume only for a paused goal.
- The core's state and providers are grouped into folders by what they hold.
- The idle scenes draw dots of three sizes: fine ones in the dark, larger toward lights
  and highlights.
- Skill helper files older builds shipped are removed when unchanged, and the
  `retired-skills` folder they were moved to goes with them.

### Fixed

- The shipped Telegram plugin's `plugin.yml` failed to parse.
- The Tasks list jumped back to its top while the agent worked.

- An MCP server that stops after it was ready shows as failed instead of ready, and its
  tools leave new threads until it is restarted from /settings.
- A tool call some models write inline with its arguments as a string is read like the
  other inline calls instead of failing.

## 0.70.2 - 2026-11-03

### Added

- Plugins: a folder with a plugin.yml under `~/.config/duskcode/rules/plugins/` brings
  skills, agents, MCP tools, providers, hooks on thread events and platforms such as a
  chat bot. They are found while duskcode runs and stay off until switched on in
  /plugins; docs/plugins.md describes them.
- Sandbox mode in /settings > access: commands run without asking, writing only in the
  working folder, the thread's workspace and temporary folders, with the config folder
  closed (Seatbelt on macOS, Landlock on Linux, which keeps writes out but not reads).
- Arbiter mode in /settings > access: an agent decides approval requests in your place
  and refuses what is destructive, outward or unclear. Each verdict shows in the chat;
  the arbiter's card in the sidebar opens its thread.
- Project memory in /settings > personalize: the agent offers to keep a short summary of
  the project and maintains it, in `~/Documents/duskcode/projects/`, never in the
  repository.
- /connect starts with a list of providers, Ollama included; each opens a form of only
  what it needs, and ctrl+o opens the page where OpenAI or Anthropic keys are made.
- Computer use can capture one app's window, even under others, and shows a cursor of
  its own where the agent clicks: an arrow with a glowing rim that rocks slightly,
  passes the mouse through and stays out of screenshots.
- `ask_agent` takes an `effort` for the subagent; its window shows the level it works at.
- The Telegram bot sets its command menu when added, and /mode without a name answers
  with buttons.
- Eleven new idle scenes in dense coloured halftone dots, a knight by his fire among
  them; they fit the window at any size.

### Changed

- The Telegram bot is the built-in `telegram` plugin: its token goes under its settings
  in config.yml, it runs whether or not a chat is open, and its pairing outlives a
  restart. /plugins replaces /tgbot.
- The token counters left the sidebar and the input and output token limits left the
  config: requests follow the model's window or the size set under /settings > models,
  and answers the model's own output cap. Older configs still load.
- skill-creator reviews its runs in Markdown instead of a browser page.
- spike, systematic-debugging and test-driven-development are rewritten as dusk_code's
  own skills.
- A subagent past `max_agents_at_work` is refused instead of queued, so the asker knows
  it is not at work.

### Fixed

- The update check runs every half hour instead of every minute, so it no longer uses up
  GitHub's request limit.
- A binary installed without its resources rebuilds them from the release on GitHub. It
  fetches only files missing or changed since the installed snapshot, shows its progress
  before the screen opens, and fails at once when the release lacks a file the build
  needs.
- Subagent cards in the sidebar are parted by a blank row when many are listed.
- Scrolled up while the agent writes, the transcript stays on what is being read;
  within three lines of the bottom it still follows the output.
- Computer use asks macOS for Accessibility, so the terminal shows up in its list to be
  switched on.
- A provider that does not answer no longer holds /model or the model search at start.
- Two writes to one memory or agent file at once no longer share a staging file.
- An empty answer after a long think is asked again instead of failing the turn, and a
  turn may take 150 tool steps instead of 50.

## 0.70.1 - 2026-11-03

### Added

- Anthropic and OpenAI in /connect next to a custom OpenAI-compatible server: pick one,
  paste an API key. Anthropic uses its Messages API with adaptive thinking and prompt
  caching. `/connect` also takes a name for the provider.
- Approvals: reading or writing outside the working folders and running commands ask
  first, once or for the session. Full access in /settings allows everything.
- Computer use on macOS: screenshot, click, type_text, press_keys and scroll, off by
  default, for models that see pictures. The screen is asked for once a session,
  typing and keys every time.
- A picture named by its path in a message goes to the model as an image.
- /tgbot mirrors the chat in a Telegram bot paired by a code, with buttons for
  questions and approvals.
- Remote MCP servers sign in with OAuth from the MCP tab of /settings.
- OpenTelemetry traces over OTLP/HTTP (`logging.traces`) and a switch that turns logs
  off.
- Subagent phases: planning, executing, reviewing, done and paused, shown in the
  sidebar.
- Install and update fetch any resource file that is missing or differs from the
  release, checked by its git hash.

### Changed

- Shipped prompts, skills and agents follow the build at every start; your own, under
  their own names, are never touched.
- Agents and skills that link to ones not installed still load; the missing links are
  shown as notes.
- The context limit follows the model's window when the provider reports it.
- Errors for invalid, unpaid or unknown keys and models say what to fix.
- A new chat's folder is named by its day, like `03_11_2026`.

### Fixed

- A compaction summary no longer keeps sources the user removed.

## 0.70.0 - 2026-11-03

### Added

- Tool calls are checked against each tool's JSON Schema before they run; a malformed
  call comes back to the model as an error it can fix in the same turn.
- Tool calls a model writes as text (`<tool_call>` blocks) are recovered and run.
- A question's answer reaches the running turn at once instead of waiting for it to end.
- `/migrate` writes config and chats into one private archive; `duskcode restore <file>`
  unpacks it offline on another machine.
- Goals have acceptance criteria the user approves, and finish only with saved evidence.
- Effort levels `minimal` and `ultra`.
- `project-tree` skill: a compact map of a repository that is kept up to date.
- An idle screen with six animated scenes after a set time without input or work; the
  wait is set under `/settings` > appearance or `appearance.idle_screen_minutes`.
- Terminal bell when a turn ends or fails (`sound_notifications`).
- The version in the bottom-right corner; the folder name when there is no git.
- A notice in the chat when a skill is saved; copy from agent windows; resume ids shown.
- Scrolling for the task board in the sidebar.

### Changed

- New look: ink neutrals, three text greys, amber for what needs attention and a dusk
  violet for names and headings; sentence case labels, no emoji.
- Subagents run at medium effort whatever the chat's effort is.
- After a mode switch the model is told which earlier tools it no longer has.
- With many subagents the sidebar shows each in two rows, so every task stays visible.
- Up and Down in the message box go to the start or end of the text before history.
- Clicked buttons darken for a moment.

### Fixed

- A stopped subagent now reports to the agent or chat that asked it.
- `tasks` accepts steps written as objects and refuses a duplicate open task.
- Token counts in the sidebar no longer run into their labels.
- Message buttons stay on their card; Markdown tables share width fairly.
- Animations no longer replay missed frames in a burst after idle.
- Databases opened by an unreleased development build start again.

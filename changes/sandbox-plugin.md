Changed
The command sandbox moved out of Dusk Code into the Workshop's Sandbox plugin. Commands
run unconfined unless a plugin confines them: a plugin's `command_wrapper` (with
`permissions: {wrap_commands: true}`) gets every command the Sandbox mode or a team's
worktree guard confines, with the folders it may write in, and runs it confined. The
Sandbox mode is offered only while such a plugin is on; a chat set to it without one asks
before each command, and a config that chooses it says once where to get the plugin. The
plugins' own sandbox stays in the core. Protocol 49.

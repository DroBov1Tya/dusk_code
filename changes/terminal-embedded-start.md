Fixed
Inside an editor's terminal (Neovim, Vim, VS Code, Zed, JetBrains, Emacs) duskcode no longer waits 4 seconds at start for answers to its graphics and keyboard queries that never come, and the tab title is written only when the chat's state changes instead of on every turn of the spinner. `DUSKCODE_GRAPHICS=kitty`, `iterm2` or `sixel` still asks for pictures there.

Added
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
  `desktop-interface.json`, read again; what 0.79.0 saved there still counts, so a Compact
  user lands in the `compact` plugin once it is installed.

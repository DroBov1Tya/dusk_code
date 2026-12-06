Added
- Interface plugins can be started: the server starts a plugin's interface program
  confined, lets it in by its hello (protocols 39 to 44, refused with the versions
  otherwise), attaches it with the interface scope and carries the protocol over its
  stdin and stdout, with the caps of the shared-core socket. Its host lines `card`,
  `picture` and `pdf` are answered with the checks of the browser's routes; `open_link`,
  `reveal`, `edit` and `use` are handed to the app that started it. `docs/plugins.md` has
  a walkthrough, "Write an interface plugin", with an example plugin in the repository
  and a runner, `cargo run -p dusk_server --example interface -- <plugin>`.
- An interface plugin now also shows the line "reach any address on the internet from its
  window": a web view loads through a system service outside the plugin's sandbox, so its
  network rules do not hold for what the window loads. On Linux an interface program is
  told where the display is. The `card` host line names the card in `card`, not `id`.

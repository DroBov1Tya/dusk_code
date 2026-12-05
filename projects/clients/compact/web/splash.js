/* The calligraphic signature appears only at startup. */
(() => {
  "use strict";
  if (navigator.webdriver || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  try {
    if (sessionStorage.getItem("dusk.splashed")) return;
    sessionStorage.setItem("dusk.splashed", "1");
  } catch { /* Private sessions can disable storage. */ }

  const overlay = document.createElement("div");
  overlay.id = "splash";
  overlay.setAttribute("aria-hidden", "true");
  overlay.append(document.getElementById("splash-brand").content.cloneNode(true));
  document.body.prepend(overlay);

  function finish() {
    overlay.remove();
    window.removeEventListener("pointerdown", finish);
    window.removeEventListener("keydown", finish);
  }
  window.addEventListener("pointerdown", finish, { once: true });
  window.addEventListener("keydown", finish, { once: true });
  overlay.addEventListener("animationend", event => {
    if (event.target === overlay) finish();
  });
  setTimeout(finish, 2000);
})();

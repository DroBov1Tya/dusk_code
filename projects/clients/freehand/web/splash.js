/* A brief appearance of the Duskcode mark at startup. The same artwork is used in the sidebar. */
(() => {
  "use strict";
  if (navigator.webdriver || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const source = document.querySelector("#side .dusk-wordmark");
  if (!source) return;
  try {
    if (sessionStorage.getItem("dusk.splashed")) return;
    sessionStorage.setItem("dusk.splashed", "1");
  } catch { /* Private sessions can disable storage. */ }

  const overlay = document.createElement("div");
  overlay.id = "splash";
  overlay.setAttribute("aria-hidden", "true");
  const brand = source.cloneNode(true);
  brand.className = "dusk-wordmark splash-brand";
  brand.querySelector("dusk-signature").setAttribute("write", "");
  overlay.append(brand);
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

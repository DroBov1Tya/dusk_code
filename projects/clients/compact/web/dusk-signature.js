/* The static and animated signatures use the same pen strokes and finished ink. */
(() => {
  "use strict";
  let master, pending, next = 0;
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  async function drawing() {
    const response = await fetch("/dusk-signature.svg");
    if (!response.ok) throw new Error("Signature unavailable");
    const doc = new DOMParser().parseFromString(await response.text(), "image/svg+xml");
    if (doc.documentElement.localName !== "svg") throw new Error("Invalid signature");
    master = doc.documentElement;
  }
  class Signature extends HTMLElement {
    async connectedCallback() {
      if (!master) {
        try { await (pending ||= drawing()); } catch { pending = null; return; }
      }
      if (!this.isConnected) return;
      const svg = document.importNode(master, true);
      const pens = [...svg.querySelectorAll("mask .pen")];
      const ink = svg.querySelectorAll("g > path");
      const instance = ++next;
      pens.forEach((pen, i) => {
        const id = `dusk-ink-${instance}-${i}`;
        pen.parentElement.id = id;
        ink[i].setAttribute("mask", `url(#${id})`);
      });
      this.replaceChildren(svg);
      if (this.hasAttribute("write") && !motion.matches) {
        this.write(pens);
      } else {
        ink.forEach(path => path.removeAttribute("mask"));
      }
    }
    write(pens) {
      const lengths = pens.map(pen => pen.getTotalLength());
      const total = lengths.reduce((sum, length) => sum + length, 0);
      let delay = 0;
      for (const [i, pen] of pens.entries()) {
        const duration = 1250 * lengths[i] / total;
        // A dashed mask with a round cap can paint a dot even at zero written length.
        // Keep each stroke transparent until its own pen actually touches the page.
        pen.animate([
          { offset: 0, opacity: 0, strokeDashoffset: 1 },
          { offset: .008, opacity: 1, strokeDashoffset: .992 },
          { offset: 1, opacity: 1, strokeDashoffset: 0 }
        ], { delay, duration, easing: "linear", fill: "backwards" });
        delay += duration;
      }
    }
  }
  customElements.define("dusk-signature", Signature);
})();

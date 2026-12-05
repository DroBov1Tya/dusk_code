function installDuskWindow(origin, key, platform) {
  if (top !== self || location.origin !== origin || location.pathname !== "/") return;

  const documentId = crypto.randomUUID();
  const post = window.ipc.postMessage.bind(window.ipc);
  const pending = new Map();
  let sequence = 0, onCommand;

  function call(command) {
    const id = ++sequence;
    return new Promise((resolve, reject) => {
      pending.set(id, { resolve, reject });
      try {
        const wire = JSON.stringify({ key, document: documentId, id, command });
        if (new Blob([wire]).size > 8 * 1024 * 1024) throw new Error("Window request is too large.");
        post(wire);
      }
      catch (error) { pending.delete(id); reject(error); }
    });
  }

  Object.defineProperty(window, "__duskDeliver", { value(message) {
    if (message.menu) {
      if (message.menu === "panel") window.freehandPanels?.togglePanel();
      else onCommand?.(message.menu, message.value);
      return;
    }
    if (message.event) {
      window.dispatchEvent(new CustomEvent("dusk-native-event", { detail: message.event }));
      return;
    }
    if (message.document !== documentId) return;
    const waiter = pending.get(message.id);
    if (!waiter) return;
    pending.delete(message.id);
    if (message.result?.Error) waiter.reject(new Error(message.result.Error));
    else waiter.resolve(message.result);
  } });

  const signedCall = command => window.dusk?.status?.()
    ? call(command) : Promise.reject(new Error("The desktop session is disconnected."));
  Object.defineProperty(window, "duskNative", { value: Object.freeze({
    request: request => signedCall({ request }),
    fileAction: (path, action, editor = "code") => signedCall({ fileAction: { path, action, editor } }),
  }) });
  Object.defineProperty(window, "freehandDesktop", { value: Object.freeze({
    platform,
    getInterface: () => call("getInterface"),
    setInterface: choice => call({ setInterface: choice }),
    setShortcuts: keys => call({ setShortcuts: keys }),
    onCommand: listener => { onCommand = listener; },
    pickFolder: () => call("pickFolder"),
    attention: () => call("attention"),
    focus: () => call("focus"),
  }) });

  // WKWebView can run navigation policy before its new-window callback. Hand a
  // clicked external link (including OAuth with noopener) directly to the OS.
  document.addEventListener("click", event => {
    const link = event.target.closest?.("a[href]");
    if (!link || event.defaultPrevented || link.origin === origin ||
        !["http:", "https:"].includes(link.protocol)) return;
    event.preventDefault();
    call({ openExternal: link.href }).catch(error => window.alert(error.message));
  });

  if (platform === "darwin") {
    document.addEventListener("mousedown", event => {
      if (event.button === 0 && event.target instanceof Element &&
          event.target.closest(".drag, #head, #drawer > header") &&
          !event.target.closest("button, a, input, h1, [role=button]")) {
        void call("dragWindow");
      }
    });
  }
}

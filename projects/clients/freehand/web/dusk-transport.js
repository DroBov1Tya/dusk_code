// Authenticate once, then multiplex the GUI's requests and subscriptions over Dusk's client protocol.
(() => {
  "use strict";
  const listeners = new Set(), pending = new Map();
  const login = document.getElementById("dusk-login");
  let socket, status, next = 0, started = false, retry;
  const token = /^#[A-Za-z0-9_-]{43}$/.test(location.hash) ? location.hash.slice(1) : null;
  if (token) history.replaceState(null, "", location.pathname + location.search);
  // Pasting a new sign-in address into this tab is a same-document navigation.
  // Handle it before FreeHand interprets the fragment as a conversation ID.
  window.addEventListener("hashchange", event => {
    if (/^#[A-Za-z0-9_-]{43}$/.test(location.hash)) {
      event.stopImmediatePropagation();
      location.reload();
    }
  }, true);

  async function authenticate(value) {
    const response = await fetch("/api/login", {
      method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify({token: value.trim()})
    });
    if (!response.ok) throw new Error(response.status === 429 ? "Too many attempts. Try again in a minute."
      : "Copy the sign-in token from the current Duskcode address.");
  }
  function promptLogin(error) {
    login.querySelector('[role="status"]').textContent = error || "";
    if (!login.open) login.showModal();
    login.querySelector("input").focus();
  }
  login.addEventListener("cancel", event => event.preventDefault());
  login.querySelector("form").addEventListener("submit", async event => {
    event.preventDefault();
    const input = login.querySelector("input");
    try { await authenticate(input.value); input.value = ""; login.close(); connect(); }
    catch (error) { promptLogin(error.message); }
  });

  function emit(event) { for (const fn of listeners) fn(event); }
  window.addEventListener("dusk-native-event", event => emit(event.detail));
  async function request(request) {
    const project = request.Project;
    const git = project?.Repository?.request;
    const desktopGit = git === "Stash" || git === "PopStash" || git?.AddRemote || git?.RemoveRemote || git?.DeleteMergedBranch;
    const nativeRequest = desktopGit || project?.GitHistory || project?.CommitPatch || request.UsageReport
      || request.Terminal || project?.WriteFile || request.Catalog?.SaveMcpServer?.old != null;
    if (window.duskNative && nativeRequest) {
      const result = await window.duskNative.request(request);
      if (result?.Error !== undefined) throw new Error(result.Error);
      return result;
    }
    if (!socket || socket.readyState !== WebSocket.OPEN) throw new Error("The connection to Duskcode was lost.");
    const id = ++next;
    return new Promise((resolve, reject) => {
      socket.send(JSON.stringify({id, request}));
      pending.set(id, {resolve, reject});
    });
  }
  function script(src) {
    return new Promise((resolve, reject) => {
      const node = document.createElement("script");
      node.src = "/" + src + ".js"; node.onload = resolve;
      node.onerror = () => reject(new Error("Failed to load " + src + ". Reload this page to retry."));
      document.body.append(node);
    });
  }
  async function startInterface() {
    const preferences = await fetch("/api/workbench/state");
    if (preferences.ok) window.freehandSavedState = await preferences.json();
    for (const src of ["state", "dusk-chat", "dusk-workbench", "dusk-files", "app", "suggestions", "i18n", "workbench", "terminal", "panels"]) {
      await script(src);
    }
    document.getElementById("app").inert = false;
    document.getElementById("input").focus();
  }
  function connect() {
    clearTimeout(retry);
    socket = new WebSocket((location.protocol === "https:" ? "wss://" : "ws://") + location.host + "/api/ws");
    socket.onmessage = ({data}) => {
      const frame = JSON.parse(data);
      if (frame.Status) {
        const first = !status;
        status = frame.Status;
        if (!started) {
          started = true;
          startInterface().catch(error => { document.getElementById("app").inert = true; alert(error.message); });
        } else if (first) window.dispatchEvent(new Event("dusk-reconnected"));
      } else if (frame.Event) emit(frame.Event);
      else if (frame.Response) {
        const {id, response} = frame.Response;
        const call = pending.get(id);
        if (!call) return;
        pending.delete(id);
        if (response?.Error !== undefined) call.reject(new Error(response.Error));
        else call.resolve(response);
      }
    };
    socket.onclose = () => {
      status = null;
      for (const call of pending.values()) call.reject(new Error("The connection to Duskcode was lost."));
      pending.clear();
      window.dispatchEvent(new Event("dusk-disconnected"));
      retry = setTimeout(checkSession, 1500);
    };
  }
  async function checkSession() {
    try {
      const response = await fetch("/api/session");
      if (response.status === 401) promptLogin();
      else if (response.ok) connect();
      else throw new Error("Duskcode is unavailable.");
    } catch { retry = setTimeout(checkSession, 2000); }
  }
  window.dusk = {
    request, status: () => status,
    subscribe(fn) { listeners.add(fn); return () => listeners.delete(fn); },
    async route(path, body) {
      if (path === "/api/model-icons") return window.duskFiles.modelIcons(body.models);
      const wb = await window.duskWorkbench.route(path, body);
      if (wb !== undefined) return wb;
      const chat = await window.duskChat.route(path, body);
      if (chat !== undefined) return chat;
      throw new Error("This action is unavailable in Duskcode.");
    }
  };
  (async () => {
    if (token) {
      try { await authenticate(token); connect(); } catch (error) { promptLogin(error.message); }
    } else await checkSession();
  })();
})();

// Human-operated workbench. Nothing here runs an agent turn or silently adds text to the model's context.
"use strict";
(() => {
  const sections = [["files", "Files", "文件"], ["git", "Git", "Git"], ...(window.duskNative ? [["terminal", "Terminal", "终端"]] : []),
    ["preview", "Web preview", "网页预览"], ["tasks", "Activity", "活动"], ["workspaces", "Workspaces", "工作空间"],
    ["usage", "Usage", "用量"], ["trash", "Trash", "废纸篓"],
    ["skills", "Skills", "技能管理"], ["appearance", "Appearance", "外观"],
    ["health", "About", "关于"], ["compaction", "Context", "上下文"], ["shortcuts", "Shortcuts", "快捷键"]];
  const prefs = recall("freehand.appearance", { language: "en", font: "system", size: 14, density: "comfortable" });
  // The active language may change after the startup preferences were loaded.
  const tr = (en, zh) => document.documentElement.lang === "zh-CN" ? zh || en : en;
  const label = (key) => { const s = sections.find((s) => s[0] === key); return tr(s[1], s[2]); };
  const defaultKeys = { new: "Mod+N", switcher: "Mod+K", settings: "Mod+,", sidebar: "Mod+B",
    files: "Alt+1", git: "Alt+2", ...(window.duskNative ? { terminal: "Mod+J" } : {}), tasks: "Alt+4", health: "Alt+5", panel: "Mod+Alt+B" };
  let recordingKey = false;
  const syncKeys = () => {
    const keys = { ...defaultKeys, ...recall("freehand.keybindings", {}) };
    desktop?.setShortcuts?.(keys).catch(() => toast("Native shortcut settings could not be updated."));
    const hint = $("new").querySelector("kbd");
    if (hint) hint.textContent = keys.new.replace("Mod+", MOD);
  };
  let selected = "files";
  // a commit message being written outlives the Git panel being drawn again (a stage, an unstage, a refresh), one per
  // repository; it is let go once committed
  const commitDrafts = new Map();
  const filesAt = new Map();                          // the Files list's folder and options, per conversation
  // pages of the settings window (the workbench draws them there) and the settings tab each is on
  const settingsTab = { workspaces: "workspaces", usage: "usage", trash: "trash",
    skills: "skills", appearance: "appearance", health: "about", compaction: "context", shortcuts: "shortcuts" };
  const button = (text, run, cls = "") => {
    const node = el("button", "btn " + cls, text);
    node.type = "button";
    node.addEventListener("click", guard(async () => {
      node.disabled = true;
      try { await run(); } finally { node.disabled = false; }
    }));
    return node;
  };
  const text = (value, cls = "lede") => el("p", cls, value);
  // a settings page's pieces: a heading with tools beside it, a box, a box with its unit, a value read out
  const heading = (title, ...tools) => {
    const node = el("div", "section-head"), box = el("span", "section-tools");
    box.append(...tools);
    node.append(el("h3", "", title), box);
    return node;
  };
  const textBox = (value = "", type = "text", placeholder = "") => {
    const node = el("input");
    node.type = type;
    node.value = value ?? "";
    node.placeholder = placeholder;
    node.spellcheck = false;
    return node;
  };
  const iconButton = (glyph, title, run, cls = "") => {
    const node = el("button", `icon ${cls}`.trim());
    node.type = "button";
    node.append(icon(glyph));
    node.title = title;
    node.setAttribute("aria-label", title);
    node.addEventListener("click", guard(async () => {
      node.disabled = true;
      try { await run(); } finally { node.disabled = false; }
    }));
    return node;
  };
  const unit = (node, word) => { const box = el("span", "unit"); box.append(node, word); return box; };
  const value = (words) => el("span", "value", words);
  const actions = (note, ...buttons) => {
    const box = el("div", "settings-actions");
    if (note) box.append(el("span", "note", note));
    box.append(...buttons);
    return box;
  };
  const disclosure = (title, ...content) => {
    const box = el("details", "more-settings"), summary = el("summary");
    summary.append(icon("chev"), title);
    box.append(summary, ...content);
    return box;
  };
  // a shortcut as the system writes it: ⌥⌘B on a Mac, Ctrl+Alt+B elsewhere
  const pretty = (combo) => {
    const parts = combo.split("+"), key = parts.pop();
    if (MOD !== "⌘") return [...parts.map((p) => (p === "Mod" ? "Ctrl" : p)), key].join("+");
    return ["Alt", "Shift", "Mod"].filter((m) => parts.includes(m))
      .map((m) => ({ Alt: "⌥", Shift: "⇧", Mod: "⌘" })[m]).join("") + key;
  };
  const row = (...nodes) => { const n = el("div", "wb-row"); n.append(...nodes); return n; };
  const field = (title, value = "", type = "text") => {
    const wrap = el("label", "wb-field");
    const input = el(type === "textarea" ? "textarea" : "input");
    if (type !== "textarea") input.type = type;
    input.value = value;
    input.spellcheck = false;
    wrap.append(el("span", "", title), input);
    return { wrap, input };
  };
  const select = (options, value, change) => {
    const node = el("select");
    for (const [v, name] of options) { const opt = el("option", "", name); opt.value = v; node.append(opt); }
    node.value = value;
    if (change) node.addEventListener("change", () => change(node.value));
    return node;
  };
  const request = (name, data = {}, sid = view.session) => {
    const query = new URLSearchParams({ ...(sid ? { session: sid } : view.cwd ? { folder: view.cwd } : {}), ...data });
    return api(`/api/workbench/${name}?${query}`);
  };
  const post = (name, data = {}, sid = view.session) =>
    api(`/api/workbench/${name}`, { ...(sid ? { session: sid } : { folder: view.cwd }), ...data });
  const danger = (title, detail, action = "Continue") => confirmDialog(title, detail, action, { danger: true });
  // Settings overlays a still-usable drawer; each surface owns its attached body independently.
  const active = (body) => body.isConnected
    && (!body.closest("dialog") || body.closest("dialog").open)
    && (!body.closest("#drawer") || !$("drawer").hidden);
  const size = (n) => n >= 1e9 ? `${(n / 1e9).toFixed(2)} GB` : fileSize(n || 0);
  const newSession = async () => { await ensureSession(); return Boolean(view.session); };
  const explainFolder = (body) => body.append(panelEmpty("folder", tr("No conversation yet", "还没有会话"), tr(
    "A conversation's files, Git and preview show here. Starting one does not call a model.",
    "会话的文件、Git 与预览会显示在这里。新建会话不会调用模型。"), button(tr("Start a conversation", "新建会话"),
    async () => { if (await newSession()) open(selected); }, "ink")));
  function feedback(path, lines = "", line = "") {
    guard(async () => {
      const quote = (line || window.getSelection()?.toString() || "").slice(0, 4000);
      const note = await askText(tr("Review feedback", "评审反馈"), tr(
        "Describe the change you want. It will be added to your draft, not sent automatically.",
        "描述需要修改的内容。反馈会加入草稿，不会自动发送给模型。"));
      if (!note) return;
      const reference = `${path}${lines ? ":" + lines : ""}`;
      putInInput(`Review: ${reference}\n${quote ? "```\n" + quote + "\n```\n" : ""}${note}`);
      keepDraft(); saveDrafts(); input.focus();
      toast(tr("Feedback added to draft", "反馈已加入草稿"));
    })();
  }
  // where Models is: a connection open, adding one, or one's advanced settings; forgotten when Settings opens
  const modelsView = {};
  let settingsHost = null, settingsKey = "";
  // A page of the settings window, drawn into *host*; open() of the same page later draws it there again.
  async function render(key, host, options = {}) {
    settingsHost = host; settingsKey = key;
    const body = el("div", "workbench");
    body.dataset.section = key;
    host.replaceChildren(body);
    body.append(text(tr("Loading…", "加载中…")));
    try {
      await panels[key](body, view.session, options);
    } catch (error) {
      if (active(body)) body.replaceChildren(text(error.message, "wb-error"),
        button(tr("Try again", "重试"), () => render(key, host, options)));
    }
  }
  async function open(key = selected) {
    if (key === "terminal") { if (window.duskNative) window.freehandPanels?.terminal.show(); return; }
    if (settingsTab[key]) {
      if (settingsHost?.isConnected && settingsHost.closest("dialog")?.open && settingsKey === key) {
        return render(key, settingsHost);
      }
      openSettings(settingsTab[key]);                 // not awaited: it settles when the window closes
      return;
    }
    if (!sections.some((s) => s[0] === key)) return;
    selected = key;
    const sid = view.session;
    const body = el("div", "workbench");
    body.dataset.section = key;
    openDrawer("workbench", label(key), [iconButton("refresh", tr("Refresh", "刷新"), () => open(key), "refresh")],
      [body]);
    if (["files", "git", "preview"].includes(key) && !sid && (key === "preview" || !view.cwd)) { explainFolder(body); return; }
    body.append(text(tr("Loading…", "加载中…")));
    try {
      await panels[key](body, sid);
    } catch (error) {
      if (active(body)) body.replaceChildren(text(error.message, "wb-error"),
        button(tr("Try again", "重试"), () => open(key)));
    }
  }
  // Spending through the period as one rising line: what was spent by each day, each session counted whole on the
  // day it was last used (by month for all time). A shape of the spending, not an invoice.
  const money = (n) => n > 0 && n < 0.01 ? "<$0.01"
    : `$${n.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
  function usageBuckets(found, period) {
    const byMonth = period === "year";
    const key = (t) => { const d = new Date(t * 1000);
      return byMonth ? `${d.getUTCFullYear()}-${d.getUTCMonth()}` : d.toISOString().slice(0, 10); };
    const buckets = [], now = new Date();
    const name = (d) => d.toLocaleDateString(undefined, byMonth ? { month: "short", timeZone: "UTC" }
      : { month: "short", day: "numeric", timeZone: "UTC" });
    if (byMonth) {                                  // the whole year, the months still to come drawn empty
      for (let m = 0; m < 12; m++) { const d = new Date(Date.UTC(now.getUTCFullYear(), m, 1));
        buckets.push({ key: key(d / 1000), label: name(d), cost: 0 }); }
    } else {
      const days = period === "week" ? 7 : now.getUTCDate();
      for (let i = days - 1; i >= 0; i--) { const d = new Date(now); d.setUTCDate(now.getUTCDate() - i);
        buckets.push({ key: key(d / 1000), label: name(d), cost: 0 }); }
    }
    const at = new Map(buckets.map((b) => [b.key, b]));
    for (const s of found) {
      const b = at.get(key(s.updated));
      if (b) b.cost += s.cost || 0;
    }
    let sum = 0;
    for (const b of buckets) { sum += b.cost; b.total = sum; }
    return buckets;
  }
  // a bar for each day (each month, for the year), each painted as the bars of the README's benchmark chart; the
  // hovered one says what was spent then and by then
  // How much of each plan is left, for the services that report it (/api/workbench/limits). Every service is drawn
  // the same way from the same shape; one that needs a program this machine lacks says which.
  function planLimits(items, again) {
    const box = el("div", "usage-limits");
    const until = (t) => {
      const mins = Math.max(0, Math.round((t * 1000 - Date.now()) / 60000)), d = Math.floor(mins / 1440);
      const h = Math.floor(mins % 1440 / 60), m = mins % 60;
      const span = d ? `${d}d ${h}h` : h ? `${h}h ${m}m` : `${m}m`;
      return tr(`Resets in ${span}`, `${span} 后重置`);
    };
    const name = (w) => w.minutes >= 10080 ? tr("Weekly limit", "每周限额")
      : w.minutes >= 1440 ? tr(`${Math.round(w.minutes / 1440)}-day limit`, `${Math.round(w.minutes / 1440)} 天限额`)
        : w.minutes ? tr(`${Math.round(w.minutes / 60)}h limit`, `${Math.round(w.minutes / 60)} 小时限额`)
          : tr("Limit", "限额");
    for (const item of items) {
      const group = el("div", "usage-limit-group"), head = el("div", "usage-limit-head");
      head.append(el("b", "", item.name));
      if (item.plan) head.append(el("span", "plan", item.plan));
      group.append(head);
      if (item.state === "ok") {
        for (const w of item.windows) {
          const left = Math.round(100 - w.used_percent), row = el("div", "usage-limit"), what = el("div", "what");
          what.append(el("b", "", name(w)), el("span", "", w.resets_at ? until(w.resets_at) : ""));
          const ring = el("span", "ring" + (left <= 10 ? " low" : ""));
          ring.style.setProperty("--left", String(left));
          ring.setAttribute("aria-hidden", "true");
          row.append(what, el("span", "left", tr(`${left}% left`, `剩余 ${left}%`)), ring);
          group.append(row);
        }
      } else {
        const missing = item.state === "missing", hint = el("div", "usage-limit-hint");
        hint.append(text(missing ? tr(`${item.name} reports what is left of a plan only through the ${item.source}, `
          + "which is not installed on this computer. Install it and sign in to see your limits here.",
          `${item.name} 只通过 ${item.source} 提供订阅的剩余额度，而这台电脑尚未安装。安装并登录后即可在这里查看。`)
          : item.state === "signed_out" ? tr(`The ${item.source} is installed but not signed in.`,
            `${item.source} 已安装但尚未登录。`)
            : tr(`The ${item.source} could not report your limits.`, `${item.source} 未能返回额度。`)
              + (item.detail ? ` ${item.detail}` : "")));
        const steps = el("div", "steps");
        for (const command of missing ? [item.install, item.login] : [item.login]) {
          if (command) steps.append(el("code", "", command));
        }
        if (missing && item.can_install) {
          steps.append(button(tr("Install Codex CLI…", "安装 Codex CLI…"), async () => {
            // the button only asks; what will run is spelled out, and nothing runs until the person agrees
            const yes = await confirmDialog(tr("Install the Codex CLI?", "安装 Codex CLI？"),
              tr(`Duskcode will run “${item.install}” on this computer. That downloads OpenAI's Codex command-line `
                + "program from the npm registry and installs it for your user account, next to your other global "
                + "npm programs. Nothing else is changed, and Duskcode does not read Codex's sign-in. Afterwards, "
                + `run “${item.login}” in a terminal to sign in. You can remove it later with `
                + "“npm uninstall -g @openai/codex”.",
              `Duskcode 将在这台电脑上运行“${item.install}”：从 npm 仓库下载 OpenAI 的 Codex 命令行程序，并安装到`
                + "你的用户账号下（与其他全局 npm 程序放在一起）。不会改动其他内容，Duskcode 也不会读取 Codex 的登录"
                + `信息。安装后请在终端运行“${item.login}”登录。之后可用“npm uninstall -g @openai/codex”卸载。`),
              tr("Install", "安装"));
            if (!yes) return;
            const done = await post("limits-install", { service: item.id, confirm: true });
            if (!done.ok) toast(tr("Codex CLI was not installed.", "Codex CLI 未能安装。")
              + (done.detail ? ` ${done.detail}` : ""));
            await again();
          }, "ink"));
        }
        steps.append(button(tr("Check again", "重新检查"), again));
        hint.append(steps);
        group.append(hint);
      }
      const foot = el("p", "lede fine-print", item.state === "ok"
        ? tr(`Reported by the ${item.source} for the account it is signed in to. `,
          `由 ${item.source} 按其登录的账号报告。`) : "");
      if (item.manage) {
        const link = el("a", "", tr("Manage usage ↗", "管理用量 ↗"));
        link.href = item.manage; link.target = "_blank"; link.rel = "noopener noreferrer";
        foot.append(link);
      }
      group.append(foot);
      box.append(group);
    }
    return box;
  }

  function usageChart(found, period) {
    const buckets = usageBuckets(found, period), n = buckets.length;
    const top = Math.max(...buckets.map((b) => b.cost), 0.01);
    const chart = el("div", "usage-chart");
    chart.setAttribute("role", "img");
    chart.setAttribute("aria-label", tr("Estimated cost over time", "预估费用随时间变化"));
    const plot = el("div", "plot"), hits = el("div", "hits"), tip = el("div", "usage-tip");
    const centre = (i) => (i + 0.5) / n * 100;
    const heights = buckets.map((b) => b.cost > 0 ? b.cost / top * 100 : 0);
    const show = (i) => {
      [...hits.children].forEach((slot, k) => slot.classList.toggle("on", k === i));
      const at = centre(i), { label, total } = buckets[i];
      tip.style.left = `${at}%`;
      tip.style.bottom = `calc(${heights[i]}% + 12px)`;
      tip.style.transform = `translateX(${-at}%)`;                  // the first and last stay inside the card
      tip.replaceChildren(el("span", "", label), el("b", "", money(buckets[i].cost)),
        el("span", "", tr(`${money(total)} to date`, `累计 ${money(total)}`)));
      chart.classList.add("reading");
    };
    buckets.forEach((b, i) => {
      const slot = el("div"), bar = el("div", "bar");
      if (heights[i]) { bar.style.height = `${heights[i]}%`; slot.append(bar); } else slot.classList.add("none");
      bar.style.animationDelay = `${Math.min(i * 12, 300)}ms`;
      slot.addEventListener("mouseenter", () => show(i));
      hits.append(slot);
    });
    hits.addEventListener("mouseleave", () => {
      chart.classList.remove("reading");
      for (const slot of hits.children) slot.classList.remove("on");
    });
    plot.append(hits, tip);
    const axis = el("div", "axis");
    for (const i of n > 2 ? [0, Math.floor((n - 1) / 2), n - 1] : [...buckets.keys()]) {
      const label = el("span", "", buckets[i].label);
      label.style.left = `${centre(i)}%`;
      label.style.transform = `translateX(${-centre(i)}%)`;
      axis.append(label);
    }
    chart.append(plot, axis);
    return chart;
  }
  // each model's share of the cost as a stretch of one ring, the ring itself the logo's colours all the way round
  // (yellow at the top, through orange, red, pink and violet, to blue and cyan), parted by a thin gap between
  // models; the total in its middle, a legend beside it, and pointing at either picks out both
  const SPECTRUM = ["#5564c8", "#6070d2", "#7176df", "#8879eb", "#9d78e2", "#a17be5", "#7787e4", "#719ede"];
  const hue = (t) => {
    const x = Math.min(Math.max(t, 0), 1) * (SPECTRUM.length - 1), i = Math.min(Math.floor(x), SPECTRUM.length - 2);
    const rgb = (c) => [1, 3, 5].map((k) => parseInt(c.slice(k, k + 2), 16));
    const [from, to] = [rgb(SPECTRUM[i]), rgb(SPECTRUM[i + 1])];
    return `rgb(${from.map((v, k) => Math.round(v + (to[k] - v) * (x - i))).join(" ")})`;
  };
  function modelRing(models, cost) {
    const box = el("div", "usage-models"), figure = el("div", "usage-ring"), legend = el("div", "usage-legend");
    const paint = el("div", "paint"), ranked = [...models].sort((a, b) => b[1].cost - a[1].cost);
    const middle = el("div", "middle"), centre = (big, small) => middle.replaceChildren(el("b", "", big),
      el("span", "", small));
    const whole = () => centre(ranked.some(([, m]) => m.priced) ? money(cost) : "—", tr(`${ranked.length} model${ranked.length === 1 ? "" : "s"}`,
      `${ranked.length} 个模型`));
    // where each priced model's stretch starts and ends, as fractions of the way round
    const spans = [];
    let at = 0;
    for (const [, m] of ranked) {
      const part = cost > 0 ? m.cost / cost : 0;
      spans.push(part > 0 ? [at, at + part] : null);
      at += part;
    }
    const parts = spans.filter(Boolean).length, gap = parts > 1 ? 2.5 : 0;
    const draw = (k) => {
      const stops = [];
      spans.forEach((span, i) => {
        if (!span) return;
        const [start, end] = span.map((t) => t * 360), from = start + gap / 2, to = Math.max(end - gap / 2, from);
        const shade = (c) => k === null || k === i ? c : `color-mix(in srgb, ${c} 22%, transparent)`;
        stops.push(`transparent ${start}deg ${from}deg`);
        for (let d = from; d < to; d += 12) stops.push(`${shade(hue(d / 360))} ${d}deg`);
        stops.push(`${shade(hue(to / 360))} ${to}deg`, `transparent ${to}deg ${end}deg`);
      });
      paint.style.background = stops.length ? `conic-gradient(${stops.join(", ")})` : "var(--fill)";
    };
    // two services can offer a model of the same name: then each says which it is
    const names = ranked.map(([m]) => modelLabel(m) || "Unknown model");
    const lines = [];
    ranked.forEach(([name, m], i) => {
      const shown = modelLabel(name) || tr("Unknown model", "未知模型");
      const twin = names.filter((n) => n === shown).length > 1;
      const share = cost > 0 && m.cost > 0 ? Math.max(1, Math.round(m.cost / cost * 100)) : 0;
      const line = el("div", "usage-model"), what = el("div", "what"), dot = el("span", "dot");
      dot.style.background = spans[i] ? hue((spans[i][0] + spans[i][1]) / 2) : "var(--fill-strong)";
      what.append(el("b", "", shown), el("span", "", [twin ? name : "",
        tr(`${m.count} model call${m.count === 1 ? "" : "s"}`, `${m.count} 次模型调用`)].filter(Boolean).join(" · ")));
      line.append(dot, what, el("span", "share", share ? `${share}%` : ""),
        el("span", "amount", m.cost > 0 || m.priced ? money(m.cost) : tr("No price", "无价格")));
      line.title = name || "";
      line.addEventListener("mouseenter", () => pick(i));
      legend.append(line);
      lines.push([line, share, shown]);
    });
    let picked = null;
    const pick = (k) => {
      if (k === picked) return;
      picked = k;
      box.classList.toggle("reading", k !== null);
      lines.forEach(([line], i) => line.classList.toggle("on", i === k));
      draw(k);
      if (k === null || !lines[k][1]) whole(); else centre(`${lines[k][1]}%`, lines[k][2]);
    };
    // the ring is one painted circle: which stretch the pointer is on is read from its angle
    figure.addEventListener("mousemove", (event) => {
      const r = figure.getBoundingClientRect(), x = event.clientX - r.left - r.width / 2;
      const y = event.clientY - r.top - r.height / 2, far = Math.hypot(x, y) / (r.width / 2);
      const t = ((Math.atan2(x, -y) / (2 * Math.PI)) + 1) % 1;
      const k = far > 0.72 && far <= 1 ? spans.findIndex((span) => span && t >= span[0] && t < span[1]) : -1;
      pick(k < 0 ? null : k);
    });
    box.addEventListener("mouseleave", () => pick(null));
    draw(null);
    whole();
    figure.append(paint, middle);
    box.append(figure, legend);
    return box;
  }
  const panels = {
    async files(body, sid) {
      // where the list was, per conversation: back from a file, or the tab opened again, it is there still
      const filesKey = sid || view.cwd;
      let { folder, root, order, mode } = filesAt.get(filesKey) || { folder: ".", root: "work", order: "name", mode: "all" };
      const tree = el("div", "file-tree"), bread = el("div", "wb-breadcrumb");
      // the filter says what it is in the field itself, as a search field does
      const search = el("input", "wb-filter");
      search.type = "search";
      search.placeholder = tr("Filter this folder", "筛选当前文件夹");
      search.setAttribute("aria-label", search.placeholder);
      search.autocomplete = "off";
      search.spellcheck = false;
      let items = [];
      const select1 = (row) => {
        tree.querySelectorAll(".file-row.selected").forEach((r) => r.classList.remove("selected"));
        row.classList.add("selected");
      };
      // a row's other actions are in its menu, under the pointer, instead of a row of buttons above the list
      const rowMenu = (anchor, item, f) => {
        select1(item);
        if (f.directory) {
          popMenu(anchor, [f.name, ["Open", () => { folder = f.path; guard(load)(); }],
            ["Copy path", () => copy(f.path, "path copied")]]);
        } else {
          const extra = [["Feedback", () => feedback(f.path)]];
          void fileMenu(anchor, sid, f.path, extra);
        }
      };
      const render = () => {
        tree.replaceChildren();
        const found = items.filter((f) => f.name.toLowerCase().includes(search.value.toLowerCase()));
        found.sort((a, b) => Number(b.directory) - Number(a.directory)
          || (order === "modified" ? b.modified - a.modified : a.name.localeCompare(b.name)));
        for (const f of found) {
          const item = el("div", "file-row");
          const name = button("", async () => {
            select1(item);
            if (f.directory) { folder = f.path; await load(); } else previewFile(sid, f.path);
          }, f.directory ? "file-name folder" : "file-name");
          name.replaceChildren(icon(f.directory ? "folder" : "file"), el("span", "", f.name));
          name.title = f.path;
          name.addEventListener("contextmenu", (event) => { event.preventDefault(); rowMenu(name, item, f); });
          const more = el("button", "icon row-more");
          more.type = "button";
          more.setAttribute("aria-label", `More for ${f.name}`);
          more.append(icon("more"));
          more.addEventListener("click", () => rowMenu(more, item, f));
          item.append(name, el("span", "sub", f.bytes == null ? "" : size(f.bytes)), more);
          tree.append(item);
        }
        if (!found.length) {
          tree.append(text(search.value ? tr("Nothing here matches.", "没有匹配的文件。")
            : tr("This folder is empty.", "此文件夹为空。"), "lede empty"));
        }
      };
      const load = async () => {
        const data = await request("files", { root, path: folder }, sid);
        if (!active(body)) return;
        folder = data.folder;
        filesAt.set(filesKey, { folder, root, order, mode });
        items = data.items;
        if (mode === "changed") {
          const changes = await api(`/api/sessions/${sid}/changes`);
          const paths = new Set(changes.files.map((f) => data.root + "/" + f.path));
          items = items.filter((f) => f.directory || paths.has(f.path));
        }
        // the folder as the steps from the top one, each a way back up
        const steps = [];
        const inside = folder.startsWith(data.root) ? folder.slice(data.root.length).split("/").filter(Boolean) : [];
        const top = root === "session" ? tr("Conversation data", "会话数据") : baseName(data.root) || data.root;
        [top, ...inside].forEach((name, i) => {
          const target = [data.root, ...inside.slice(0, i)].join("/");
          if (i) steps.push(el("span", "crumb-sep", "/"));
          const step = button(name, () => { folder = target; return load(); }, "crumb");
          step.title = target;
          step.disabled = i === inside.length;
          steps.push(step);
        });
        bread.replaceChildren(...steps);
        bread.title = folder;
        render();
      };
      search.addEventListener("input", render);
      const tools = el("button", "icon");
      tools.type = "button";
      tools.title = tr("View options and actions", "显示选项与操作");
      tools.setAttribute("aria-label", tr("Folder actions", "文件夹操作"));
      tools.setAttribute("aria-haspopup", "menu");
      tools.append(icon("more"));
      const tick = (on, words) => `${on ? "✓ " : ""}${words}`;
      tools.addEventListener("click", () => popMenu(tools, [
        tr("Show", "显示"),
        [tick(root === "work" && mode === "all", tr("All files", "全部文件")), () => {
          root = "work"; mode = "all"; folder = "."; guard(load)(); }],
        ...(sid ? [[tick(mode === "changed", tr("Changed files", "改动的文件")), () => {
          root = "work"; mode = "changed"; folder = "."; guard(load)(); }]] : []),
        "-",
        [tr("Copy folder path", "复制文件夹路径"), () => copy(folder, "folder path copied")],
      ]));
      const bar = row(bread, tools);
      bar.classList.add("files-bar");
      body.replaceChildren(bar, search, tree);
      await load();
    },
    async git(body, sid) {
      const data = await request("git", {}, sid);
      if (!active(body)) return;
      const content = el("div", "git-content"), tabs = el("div", "wb-tabs");
      const refresh = () => open("git");
      const op = async (action, extra = {}) => {
        const result = await post("git", { action, ...extra }, sid);
        if (result.output) toast(result.output.slice(-300));
        if (result.path) {
          await addProject(result.path);
          toast("Worktree created. New conversations here have an isolated working folder.");
        } else await refresh();
      };
      const remote = async (action) => {
        if (await danger(cap(action), "Use this branch's configured remote? Git credentials and hooks are used. "
          + "Pull is fast-forward only; push never force-pushes.", cap(action))) {
          await op(action, { confirm: true });
        }
      };
      const summary = el("span", "git-branch");
      summary.append(icon("gitbranch"), el("b", "", data.branch || tr("Detached HEAD", "游离 HEAD")));
      const sync = data.ahead || data.behind ? `↑${data.ahead} ↓${data.behind}`
        : data.upstream ? tr("Up to date", "已同步") : tr("No upstream", "未设置上游");
      summary.append(el("span", "git-sync", sync));
      summary.title = [data.root, data.upstream || tr("No upstream", "未设置上游")].join("\n");
      const more = iconButton("more", tr("Git actions", "Git 操作"), () => popMenu(more, [
        ...["fetch", "pull", "push"].map((action) => [tr(cap(action)), () => guard(remote)(action)]),
        ...(data.checkoutRoot && data.files.length ? [[tr("Stash (including untracked)", "贮藏（含未跟踪文件）"), guard(async () => {
          if (await confirmDialog("Stash working changes?", "Tracked and untracked changes will be set aside in this checkout.", "Stash"))
            await op("stash", { confirm: true });
        })]] : []),
        ...(data.checkoutRoot && data.stashes.length ? [[tr("Pop stash", "恢复最近的贮藏"), guard(async () => {
          if (await confirmDialog("Apply the latest stash?", data.stashes[0], "Pop stash")) await op("stash-pop", { confirm: true });
        })]] : []),
      ]), "git-options");
      more.setAttribute("aria-haspopup", "menu");
      const heading = row(summary, more);
      heading.classList.add("git-heading");
      body.replaceChildren(heading, tabs, content);
      const views = {
        Changes() {
          const chosen = new Set(), list = el("div", "git-files"), patch = el("div", "git-patch diff");
          const selection = row();
          selection.hidden = true;
          selection.classList.add("git-selection");
          patch.tabIndex = 0;
          const detail = el("div", "wb-review"), selected = { path: "", staged: false };
          const show = async (file, staged) => {
            selected.path = file.path; selected.staged = staged;
            const diff = await request("git-diff", { path: file.path, staged: staged ? "1" : "0",
              untracked: file.index === "?" ? "1" : "0" }, sid);
            if (!active(body)) return;
            // coloured as the conversation's diffs are, and opened with the file rather than below the fold
            patch.innerHTML = diff.patch ? diffHtml(diff.patch) : "";
            if (!diff.patch) patch.textContent = tr("No textual difference.", "没有文本差异。");
            if (diff.cut) patch.append(text(tr("Diff truncated", "差异已截断")));
            list.querySelectorAll(".wb-row").forEach((r) => r.classList.toggle("on", r.dataset.path === file.path));
            detail.replaceChildren(row(text(tr(staged ? "Staged" : "Working tree", staged ? "已暂存" : "工作目录")),
              button("Preview", () => previewFile(sid, data.root + "/" + file.path)),
              button("Feedback", () => feedback(file.path)),
              button("Copy path", () => copy(data.root + "/" + file.path, "file path copied"))), patch);
          };
          for (const f of data.files) {
            const check = el("input"); check.type = "checkbox"; check.setAttribute("aria-label", `Select ${f.path}`);
            check.addEventListener("change", () => {
              if (check.checked) chosen.add(f.path); else chosen.delete(f.path);
              selection.hidden = !chosen.size;
            });
            const name = button("", () => show(f, false), "file-name");
            const code = `${f.index}${f.worktree}`.trim() || "M";
            name.replaceChildren(el("span", `git-st st-${code[0] === "?" ? "U" : code[0]}`, code), el("span", "",
              f.path));
            const line = row(check, name);
            line.dataset.path = f.path;
            if (f.index !== " " && f.index !== "?") line.append(value(tr("Staged", "已暂存")));
            list.append(line);
          }
          if (!data.files.length) list.append(panelEmpty("checkCircle", tr("Nothing to commit", "没有可提交的内容"),
            tr("Working tree clean", "工作区干净")));
          const message = field("Commit message");
          message.input.value = commitDrafts.get(data.root) || "";
          message.input.addEventListener("input", () => commitDrafts.set(data.root, message.input.value));
          const selectedPaths = () => {
            if (!chosen.size) throw new Error("Select files first.");
            return [...chosen];
          };
          selection.append(button("Stage selected", () => op("stage", { paths: selectedPaths() })),
            button("Unstage", () => op("unstage", { paths: selectedPaths() })),
            button("Discard changes…", async () => {
              const paths = selectedPaths();
              if (await danger("Discard uncommitted changes?", paths.join("\n"), "Discard"))
                await op("discard", { paths, confirm: true });
            }, "danger"));
          content.replaceChildren(list, selection, detail);
          if (data.files.length) content.append(message.wrap,
            button("Commit staged", async () => {
              if (await confirmDialog("Commit staged files?", "Git hooks and signing run as configured. "
                + "Only the index is committed.", "Commit")) {
                const said = message.input.value;
                commitDrafts.delete(data.root);             // before the panel is drawn again around the commit
                try { await op("commit", { message: said }); }
                catch (err) { commitDrafts.set(data.root, said); throw err; }
              }
            }));
          if (data.files.some((f) => `${f.index}${f.worktree}`.includes("U")
            || ["AA", "DD"].includes(`${f.index}${f.worktree}`))) {
            content.append(text("Resolve conflicting files in your editor, then stage."));
          }
          if (data.files.length) show(data.files[0], false).catch(() => {});
        },
        History() {
          content.replaceChildren();
          const detail = el("pre", "git-patch");
          let selection = 0;
          for (const c of data.commits) {
            content.append(button([c.id.slice(0, 9), c.author, c.date, c.subject].join("\t"), async () => {
              const current = ++selection;
              const found = await request("git-commit", { commit: c.id }, sid);
              if (current === selection) detail.textContent = found.patch + (found.cut ? "\n[Truncated]" : "");
            }, "commit-row"));
          }
          if (!data.commits.length) content.append(text(tr("No commits in this folder yet.", "此文件夹还没有提交。")));
          content.append(detail, el("h3", "", tr("Stashes", "贮藏")), el("pre", "", data.stashes.join("\n") || tr("No stashes", "没有贮藏")));
        },
        Branches() {
          content.replaceChildren();
          for (const branch of data.branches) content.append(row(el("code", "file-name", branch),
            button("Switch", () => op("switch", { branch })), ...(branch !== data.branch ? [button(tr("Delete…", "删除…"), async () => {
              if (await danger("Delete merged branch?", branch + " will be removed if Git considers it merged.", "Delete"))
                await op("branch-delete", { branch, confirm: true });
            })] : []), button("Merge…", async () => {
              if (await danger("Merge branch?", `Merge ${branch} into ${data.branch}?`, "Merge"))
                await op("merge", { branch });
            })));
          content.append(button("Create & switch branch…", async () => {
            const branch = await askText("New branch", "Branch name");
            if (branch) await op("branch", { branch });
          }));
        },
        Remotes() {
          content.replaceChildren(text("Git uses its own credentials. Do not put passwords in remote URLs."));
          for (const name of data.remotes) content.append(card(name, "", button("Remove…", async () => {
            if (await danger("Remove remote?", "Local branches and commits are kept.", "Remove"))
              await op("remote-remove", { name, confirm: true });
          })));
          content.append(button("Add remote…", async () => {
            const name = await askText("Remote name", "For example: origin");
            if (!name) return;
            const url = await askText("Remote URL", "HTTPS or git@host:repository; no embedded passwords.");
            if (url && await confirmDialog("Add remote?", name + " → " + url, "Add remote"))
              await op("remote-add", { name, url, confirm: true });
          }));
        },
        Worktrees() {
          content.replaceChildren(text("Parallel conversations sharing a folder can overlap. A worktree isolates "
            + "files and the Git index while sharing repository history."));
          for (const w of data.worktrees) content.append(card(w.branch || "Detached HEAD", w.worktree,
            button("Open project", () => addProject(w.worktree)), button("Remove…", async () => {
              if (await danger("Remove worktree?", "Only a clean worktree without active conversations can be removed. "
                + "Git refuses dirty trees. The branch and history are kept.", "Remove"))
                await op("worktree-remove", { path: w.worktree, confirm: true });
            }, "danger")));
          content.append(button("New isolated worktree…", async () => {
            const branch = await askText("New worktree",
              "New branch name. Dusk creates the worktree beside the repository.");
            if (branch) await op("worktree-add", { branch });
          }));
        },
      };
      for (const [name, draw] of Object.entries(views)) {
        const tab = button(name, () => {
          tabs.querySelectorAll("button").forEach((b) => b.classList.toggle("on", b.dataset.name === name)); draw();
        });
        tab.dataset.name = name; tabs.append(tab);
      }
      tabs.firstChild.classList.add("on"); views.Changes();
    },
    async preview(body, sid) {
      const saved = recall("freehand.previewURLs", {});
      const frame = el("iframe", "dev-preview"); frame.title = "Local development server";
      frame.setAttribute("sandbox", "allow-scripts allow-forms allow-same-origin allow-modals allow-downloads");
      frame.referrerPolicy = "no-referrer";
      const tool = iconButton;
      const address = textBox(saved[sid] || "", "text", "localhost:3000");
      address.className = "preview-address";
      address.setAttribute("aria-label", tr("Development server URL", "开发服务器地址"));
      const stage = el("div", "preview-stage");
      const problem = el("p", "preview-problem");
      // a page as wide as the panel, or as a phone is
      let phone = recall("freehand.previewPhone", false);
      const fit = () => {
        stage.classList.toggle("phone", phone);
        for (const [node, on] of [[wide, !phone], [narrow, phone]]) node.setAttribute("aria-pressed", String(on));
      };
      const load = () => {
        const typed = address.value.trim() || "localhost:3000";
        const u = new URL(/^[a-z]+:\/\//i.test(typed) ? typed : `http://${typed}`);
        if (!["http:", "https:"].includes(u.protocol) || !["127.0.0.1", "localhost"].includes(u.hostname)
          || !u.port || u.username || u.password || u.port === location.port) throw new Error("Use a different local "
            + "development port, not Duskcode's own service. Example: http://localhost:3000");
        address.value = typed;
        // Cookies are host-scoped, not port-scoped. Never disclose this app's cookie to a development server.
        u.hostname = location.hostname === "localhost" ? "127.0.0.1" : "localhost";
        frame.src = u.href;
        saved[sid] = typed; keep("freehand.previewURLs", saved);
        stage.replaceChildren(frame);
        problem.textContent = tr("A blank page? The server may refuse to be framed: open it in your browser.",
          "页面空白？服务器可能禁止嵌入，请在浏览器中打开。");
      };
      const connect = () => { try { load(); } catch (error) { problem.textContent = error.message; } };
      const form = el("form", "preview-bar");
      const wide = tool("monitor", tr("As wide as the panel", "与面板同宽"), () => { phone = false;
        keep("freehand.previewPhone", false); fit(); }, "toggle");
      const narrow = tool("phone", tr("As wide as a phone", "手机宽度"), () => { phone = true;
        keep("freehand.previewPhone", true); fit(); }, "toggle");
      const devices = el("span", "preview-devices");
      devices.append(wide, narrow);
      form.append(tool("refresh", tr("Load again", "重新加载"), connect), address, devices,
        tool("external", tr("Open in your browser", "在浏览器中打开"), () => {
          connect(); if (frame.src) window.open(frame.src, "_blank", "noopener,noreferrer");
        }));
      form.addEventListener("submit", (event) => { event.preventDefault(); connect(); });
      const terminal = button(tr("Open a terminal", "打开终端"), () => window.freehandPanels?.terminal.show());
      const go = button(tr("Open", "打开"), connect, "ink");
      stage.append(panelEmpty("globe", tr("Preview a local site", "预览本地网站"), tr("Start your dev server in a "
        + "terminal, then type its address above. Only addresses on this computer open here.", "先在终端里启动开发"
        + "服务器，再在上方输入它的地址。这里只能打开本机地址。"), ...(window.duskNative ? [terminal] : []), go));
      fit();
      body.replaceChildren(form, stage, problem);
      if (saved[sid]) connect();
    },
    async tasks(body) {
      // Cards are kept by conversation and changed in place as the list is fetched again, so a clock keeps
      // running, a button pressed keeps its state, and a card that leaves the tab folds away instead of vanishing.
      let filter = "running", first = true, items = [];
      const cards = new Map(), list = el("div", "act-list"), tabs = el("div", "wb-tabs act-tabs");
      const bar = el("div", "act-bar"), all = el("button", "btn act-all", tr("Mark all reviewed", "全部标为已查看"));
      all.type = "button";
      bar.append(tabs, all);
      body.replaceChildren(bar, list);
      const reviewedAt = (s) => (s.id in seen ? seen[s.id] : s.seen || 0);
      const unread = (s) => !s.busy && s.updated > reviewedAt(s) + 1;
      const failed = (s) => !s.busy && ["error", "failed", "interrupted"].includes(s.status);
      // failed ones wait here until looked at, as the unread do: reviewed, they leave, and All still lists them
      const tests = { running: (s) => s.busy, failed: (s) => failed(s) && unread(s), unread, all: () => true };
      const ago = (ts) => {
        const m = Math.round(Math.max(Date.now() / 1000 - ts, 0) / 60);
        return m < 1 ? tr("just now", "刚刚") : m < 60 ? tr(`${m} min ago`, `${m} 分钟前`)
          : m < 1440 ? tr(`${Math.round(m / 60)} h ago`, `${Math.round(m / 60)} 小时前`)
            : tr(`${Math.round(m / 1440)} d ago`, `${Math.round(m / 1440)} 天前`);
      };
      const clock = (since) => {
        const t = Math.max(0, Math.floor(Date.now() / 1000 - since));
        const pad = (n) => String(n).padStart(2, "0");
        return t < 60 ? `${t}s` : t < 3600 ? `${Math.floor(t / 60)}:${pad(t % 60)}`
          : `${Math.floor(t / 3600)}:${pad(Math.floor(t / 60) % 60)}:${pad(t % 60)}`;
      };
      const doingText = (d) => !d ? tr("Working in another window", "在另一个窗口中运行")
        : { thinking: tr("Working", "工作中"), writing: tr("Writing a reply", "正在写回复"),
          retrying: tr("Retrying…", "正在重试…"), compacting: tr("Compacting the context…", "正在压缩上下文…"),
          tool: tr(`Using ${d.text}…`, `正在使用 ${d.text}…`) }[d.kind] || d.text || tr("Working…", "运行中…");
      const statusText = (s) => ({ replied: tr("Done", "已完成"), error: tr("Failed", "失败"),
        failed: tr("Failed", "失败"), interrupted: tr("Interrupted", "已中断") })[s.status]
        || (s.status ? s.status.replace(/_/g, " ") : tr("Idle", "空闲"));
      const leave = (card) => {                       // fold away, then go; the list says so when it is empty
        if (card.classList.contains("leaving")) return;
        card.style.height = `${card.offsetHeight}px`;
        card.classList.add("leaving");
        requestAnimationFrame(() => { card.style.height = "0px"; });
        setTimeout(() => { card.remove(); drawEmpty(); }, 260);
      };
      const review = (ids) => {
        const before = ids.map((id) => [id, seen[id]]);
        for (const id of ids) markSeen(id);
        drawSessions();
        for (const id of ids) if (cards.get(id) && !tests[filter](items.find((s) => s.id === id) || {})) {
          leave(cards.get(id)); cards.delete(id);
        }
        drawTabs();
        toast(ids.length === 1 ? tr("Marked as reviewed", "已标为已查看")
          : tr(`${ids.length} marked as reviewed`, `已将 ${ids.length} 个标为已查看`), [tr("Undo", "撤销"), () => {
          for (const [id, at] of before) unmarkSeen(id, at);
          drawSessions();
          load().catch(() => {});
        }]);
      };
      const make = (s) => {
        const card = el("div", "act-card");
        card.tabIndex = 0;
        card.setAttribute("role", "button");
        card.dataset.id = s.id;
        const dot = el("span", "act-dot"), main = el("div", "act-main"), side = el("div", "act-side");
        const title = el("div", "act-title"), sub = el("div", "act-sub"), now = el("div", "act-now");
        const actions = el("div", "act-actions");
        main.append(title, sub, now);
        card.append(dot, main, side, actions);
        const go = () => openSession(s.id);
        card.addEventListener("click", (event) => { if (!event.target.closest("button")) go(); });
        card.addEventListener("keydown", (event) => {
          if (event.key === "Enter" && event.target === card) { event.preventDefault(); go(); }
        });
        return card;
      };
      const fill = (card, s) => {
        const [dot, main, side, actions] = card.children;
        const [title, sub, now] = main.children;
        const kind = s.busy ? "working" : failed(s) ? "failed" : unread(s) ? "unread" : "idle";
        if (card.dataset.kind !== kind) {
          card.dataset.kind = kind;
          dot.className = `act-dot ${kind}`;
          if (kind === "working") dot.style.animationDelay = `-${(Date.now() % 5200) / 1000}s`;
          actions.replaceChildren();
          if (s.busy) {
            // a small round stop, there while the row is pointed at or reached by keyboard
            const stop = el("button", "icon act-stop");
            stop.type = "button";
            stop.title = tr("Stop", "停止");
            stop.setAttribute("aria-label", tr("Stop", "停止"));
            stop.append(icon("stop"));
            stop.addEventListener("click", guard(async () => {
              stop.disabled = true;
              stop.title = tr("Stopping…", "正在停止…");
              await api(`/api/sessions/${s.id}/interrupt`, {});
            }));
            actions.append(stop);
          } else if (kind !== "idle") {
            const done = el("button", "icon act-review");
            done.type = "button";
            done.title = tr("Mark reviewed", "标为已查看");
            done.setAttribute("aria-label", done.title);
            done.append(icon("check"));
            done.addEventListener("click", () => review([s.id]));
            actions.append(done);
          }
        }
        title.textContent = s.title || tr("(no title)", "（无标题）");
        // where, with what, and how far it has got: one quiet line
        const project = s.project === "No project" ? tr("Conversation", "对话") : s.project;
        const progress = s.busy ? [s.steps ? tr(`${s.steps} steps`, `${s.steps} 步`) : "",
          s.commands ? tr(`${s.commands} commands`, `${s.commands} 条命令`) : ""] : [];
        sub.textContent = [project, s.branch, modelLabel(s.model), ...progress].filter(Boolean).join(" · ");
        if (s.busy) {
          // what the conversation's own live line says: its latest step's description, kept while the model
          // thinks between steps; a command only when its step has none, as the conversation shows it
          const d = s.doing, raw = d?.kind === "command" && !d.label;
          now.className = "act-now" + (raw ? " cmd" : "");
          now.replaceChildren(...(raw ? [icon("prompt"), el("code", "", d.text)]
            : [el("span", "shimmer", d?.label || doingText(d))]));
          now.title = raw ? d.text : d?.label || "";
          card.dataset.since = String(s.since || s.updated);
          side.replaceChildren(el("span", "act-clock", clock(Number(card.dataset.since))));
        } else {
          now.className = "act-now" + (failed(s) ? " bad" : "");
          now.title = s.summary || "";
          now.textContent = failed(s) && s.summary ? `${statusText(s)}: ${s.summary}` : statusText(s);
          side.replaceChildren(el("span", "act-ago", ago(s.updated)));
        }
      };
      const empty = () => panelEmpty("activity", { running: tr("Nothing running", "没有运行中的会话"),
        failed: tr("Nothing failed", "没有失败的会话"), unread: tr("All caught up", "都看过了"),
        all: tr("No conversations", "没有会话") }[filter], {
        running: tr("Conversations that are working appear here, with what they are doing.",
          "正在运行的会话会显示在这里，以及它们此刻在做什么。"),
        all: "" }[filter] ?? tr("Reviewed ones leave this list; All still has them.",
        "标为已查看后会离开这个列表，“全部”里仍然能找到。"));
      const drawEmpty = () => {
        const none = !list.querySelector(".act-card:not(.leaving)"), shown = list.querySelector(".act-empty");
        if (none && !shown) { const e = empty(); e.classList.add("act-empty"); list.append(e); }
        if (!none && shown) shown.remove();
        all.hidden = !(filter === "failed" || filter === "unread") || none;
      };
      const drawTabs = () => {
        for (const tab of tabs.children) {
          const n = tab.dataset.filter === "all" ? 0 : items.filter(tests[tab.dataset.filter]).length;
          tab.classList.toggle("on", tab.dataset.filter === filter);
          tab.querySelector(".count").textContent = n ? String(n) : "";
        }
      };
      const load = async () => {
        const data = await request("tasks");
        if (!active(body)) return;
        items = data.items;
        // opened with nothing running, it shows what finished since it was looked at: what its badge counted
        if (first && !items.some((s) => s.busy) && items.some(unread)) filter = "unread";
        first = false;
        const shown = items.filter(tests[filter]);
        const ids = new Set(shown.map((s) => s.id));
        for (const [id, card] of cards) if (!ids.has(id)) { leave(card); cards.delete(id); }
        let at = null;                                  // in the order of the list, new ones in their place
        for (const s of shown) {
          let card = cards.get(s.id);
          if (!card) { card = make(s); cards.set(s.id, card); card.classList.add("entering"); }
          fill(card, s);
          const next = at ? at.nextElementSibling : list.firstElementChild;
          if (next !== card) list.insertBefore(card, next);
          at = card;
        }
        drawTabs();
        drawEmpty();
      };
      for (const [key, en, zh] of [["running", "Running", "运行中"], ["failed", "Failed", "失败"],
        ["unread", "Needs review", "待查看"], ["all", "All", "全部"]]) {
        const tab = el("button", "btn", tr(en, zh));
        tab.type = "button";
        tab.dataset.filter = key;
        tab.append(el("span", "count"));
        tab.addEventListener("click", () => {
          if (filter === key) return;
          filter = key;
          for (const card of cards.values()) card.remove();
          cards.clear();
          list.replaceChildren();
          load().catch(() => {});
        });
        tabs.append(tab);
      }
      all.addEventListener("click", () => review(items.filter(tests[filter]).map((s) => s.id)));
      await load();
      if (!active(body)) return;
      let tick = 0;
      const timer = setInterval(() => {
        if (!active(body)) { clearInterval(timer); return; }
        for (const card of cards.values()) {
          const clockNode = card.querySelector(".act-clock");
          if (clockNode) clockNode.textContent = clock(Number(card.dataset.since));
        }
        if (++tick % 3 === 0) load().catch(() => {});
      }, 1000);
    },
    async workspaces(body) {
      const { items } = await request("workspaces");
      if (!active(body)) return;
      body.replaceChildren(el("h3", "", tr("Folders", "目录")));
      for (const p of items) body.append(card(p.name, p.path,
        button(tr("Open project", "打开项目"), () => openFolder(p.path))));
      if (!items.length) body.append(el("div", "card empty", tr("No workspaces yet.", "还没有工作空间。")));
    },
    async usage(body) {
      const data = await request("usage");
      if (!active(body)) return;
      let period = "week";
      const services = [...new Set(data.items.map(s => s.service).filter(Boolean))].sort();
      let service = "", limitItems = [];
      const mine = (s) => !service || s.service === service;
      const PERIODS = [["week", tr("7 days", "7 天")], ["month", tr("This month", "本月")],
        ["year", tr("This year", "本年")]];
      const periods = seg(PERIODS, period, (v) => { period = v; draw(); });
      periods.setAttribute("role", "group");
      periods.setAttribute("aria-label", tr("Period", "时间范围"));
      const tokens = (n) => n >= 1e9 ? `${(n / 1e9).toFixed(1)}B` : n >= 1e6 ? `${(n / 1e6).toFixed(1)}M`
        : n >= 1e3 ? `${Math.round(n / 1e3)}K` : String(n);
      const since = (p, back = 0) => {
        const d = new Date();
        if (p === "year") d.setUTCFullYear(d.getUTCFullYear() - back, 0, 1);
        else if (p === "month") d.setUTCMonth(d.getUTCMonth() - back, 1);
        else d.setUTCDate(d.getUTCDate() - 6 - 7 * back);
        d.setUTCHours(0, 0, 0, 0);
        return d.getTime() / 1000;
      };
      const result = el("div", "usage-result"), draw = () => {
        periods.querySelectorAll("button").forEach((b, i) => b.classList.toggle("on", PERIODS[i][0] === period));
        const from = since(period);
        const found = data.items.filter((s) => s.updated >= from && mine(s));
        const cost = found.reduce((n, s) => n + (s.cost || 0), 0);
        const calls = found.reduce((n, s) => n + s.calls, 0);
        const unpriced = found.reduce((n, s) => n + s.unpriced, 0);
        const priced = calls - unpriced;
        // the same stretch of the period before, so "up 30%" compares like with like
        let change = null;
        {
          const start = since(period, 1), stop = period === "week" ? from : Math.min(from, start + (Date.now() / 1000 - from));
          const before = data.items.filter((s) => s.updated >= start && s.updated < stop && mine(s));
          const earlier = before.reduce((n, s) => n + s.cost, 0);
          if (earlier > 0 && calls && !unpriced && before.every(s => !s.unpriced)) change = cost / earlier - 1;
        }

        const overview = el("div", "usage-overview"), head = el("div", "usage-head"), total = el("div", "usage-total");
        const whole = priced || !calls ? money(cost) : "—", cents = /^\$[\d,]+\.\d\d$/.test(whole) ? whole.slice(-3) : "";
        const figure = el("b", "", cents ? whole.slice(0, -3) : whole);
        if (cents) figure.append(el("small", "", cents));
        const caption = { month: tr("Recorded cost this month", "本月记录的费用"),
          week: tr("Recorded cost in the last 7 days", "最近 7 天记录的费用"),
          year: tr("Recorded cost this year", "今年记录的费用") }[period];
        total.append(el("span", "label", caption), figure);
        if (change !== null) {
          const was = { month: tr("the same days last month", "上月同期"), week: tr("the 7 days before",
            "前 7 天"), year: tr("the same days last year", "去年同期") }[period];
          const pct = `${Math.abs(Math.round(change * 100))}%`;
          total.append(el("span", "change", change >= 0
            ? tr(`↑ ${pct} on ${was}`, `较${was}上升 ${pct}`) : tr(`↓ ${pct} on ${was}`, `较${was}下降 ${pct}`)));
        }
        head.append(total, periods);
        overview.append(head);
        // nothing spent in the period: a sentence that says so, not an empty chart that looks broken
        overview.append(cost > 0 ? usageChart(found, period)
          : el("div", "usage-empty", calls
            ? tr("No recorded charges in this period.", "此期间没有记录到费用。")
            : tr("No model calls in this period.", "此期间没有模型调用。")));
        const figures = el("div", "usage-figures");
        const stat = (label, n) => { const box = el("div", "usage-stat");
          box.append(el("span", "", label), el("b", "", n)); return box; };
        figures.append(stat(tr("Model calls", "模型调用"), calls.toLocaleString()),
          stat(tr("Per priced call", "每次有价格的调用"), priced ? money(cost / priced) : "—"),
          stat(tr("Input tokens", "输入 tokens"), tokens(found.reduce((n, s) => n + (s.input || 0), 0))),
          stat(tr("Output tokens", "输出 tokens"), tokens(found.reduce((n, s) => n + (s.output || 0), 0))));
        overview.append(figures);
        result.replaceChildren(overview);

        const models = new Map();
        for (const s of found) {
          const m = models.get(s.model) || { cost: 0, priced: false, count: 0 };
          m.cost += s.cost || 0; m.count += s.calls; m.priced = m.priced || s.unpriced < s.calls;
          models.set(s.model, m);
        }
        if (!models.size) return;
        result.append(el("h3", "", tr("By model", "按模型")), modelRing(models, cost));
        if (unpriced) result.append(text(tr(
          `No price was recorded for ${unpriced} of ${calls} calls. Their tokens are included.`,
          `${calls} 次调用中有 ${unpriced} 次未记录价格。它们的 tokens 已计入。`)));
      };
      // asked apart from the totals: a service may take seconds to answer, and the page should not wait for it
      const limitsBox = el("div", "usage-limits-slot");
      const drawLimits = () => {
        const shown = limitItems.filter((item) => !service || item.service === service);
        limitsBox.replaceChildren(...(shown.length ? [el("h3", "", tr("Plan limits", "订阅额度")),
          planLimits(shown, () => loadLimits(true))] : []));
      };
      const loadLimits = async (fresh) => {
        const found = await request("limits", fresh ? { fresh: 1 } : {}).catch(() => ({ items: [] }));
        if (!active(body)) return;
        limitItems = found.items;
        drawLimits();
      };
      loadLimits(false);
      const filter = el("label", "usage-filter");
      filter.append(el("span", "", tr("Service", "服务")), select([["", tr("All services", "全部服务")],
        ...services.map((name) => [name, name])], service, (value) => { service = value; drawLimits(); draw(); }));
      filter.hidden = !services.length;
      body.replaceChildren(filter, limitsBox, result, text(tr(
        "Calls are grouped by UTC date. Older calls without a saved service appear under All services.",
        "按 UTC 日期汇总。未保存服务的旧调用显示在“全部服务”中。"), "lede fine-print"));
      draw();
    },
    async trash(body) {
      const data = await request("trash");
      if (!active(body)) return;
      body.replaceChildren();
      for (const s of data.items) {
        const forget = button(tr("Delete…", "删除…"), async () => {
          if (!await danger(tr("Delete for good?", "永久删除？"), tr(`“${s.title || s.id}” and its history cannot `
            + "be brought back. The files it changed stay as they are.", `“${s.title || s.id}”及其记录将无法恢复。`
            + "它改动过的文件保持不变。"), tr("Delete", "删除"))) return;
          await post("purge", { id: s.id, confirm: s.id }); await open("trash");
        }, "danger");
        forget.title = tr("Delete permanently", "永久删除");
        body.append(card(s.title || s.id, s.cwd ? short(s.cwd) : tr("No project", "无项目"),
          button(tr("Restore", "恢复"), async () => {
            const done = await post("restore", { id: s.id }); await loadOverview(); await openSession(done.id);
          }), forget));
      }
      if (!data.items.length) body.append(el("div", "card empty", tr("Trash is empty.", "废纸篓是空的。")));
      body.append(text(tr("Restoring brings back the history, attachments and snapshots. Deleting for good does not "
        + "touch the files a conversation changed.", "恢复会带回记录、附件与快照。永久删除不会改动会话改过的文件。")));
    },
    async compaction(body) {
      const { values } = await request("advanced");
      if (!active(body)) return;
      const percent = field(tr("Start at", "触发阈值"), String(values.auto_compact_percent), "number");
      percent.input.min = "60"; percent.input.max = "80";
      let enabled = values.auto_compact;
      body.replaceChildren(card(tr("Summarize automatically", "自动压缩"),
        tr("Compact conversation history when the context reaches the threshold.", "到达阈值时压缩会话历史。"),
        toggle(enabled, (on) => { enabled = on; }, tr("Summarize automatically", "自动压缩"))),
        card(tr("Context threshold", "上下文阈值"), "60–80%", unit(percent.input, "%")),
        actions("", button(tr("Save", "保存"), async () => {
          await post("advanced", { values: { auto_compact: enabled, auto_compact_percent: percent.input.value } });
          toast(tr("Settings saved", "设置已保存"));
        }, "ink")));
    },
    async limits(body) {
      const { values } = await request("advanced");
      if (!active(body)) return;
      const timeout = field("Model timeout", String(values.model_timeout_seconds), "number");
      timeout.input.min = "5"; timeout.input.max = "3600";
      const attempts = field("Maximum attempts", String(values.max_attempts), "number");
      attempts.input.min = "1"; attempts.input.max = "20";
      body.replaceChildren(disclosure(tr("Commands and network", "命令与网络"),
        card("Model timeout", "Seconds to wait for a response", unit(timeout.input, "s")),
        card("Maximum attempts", "Includes the first attempt", attempts.input),
        actions("", button(tr("Save", "保存"), async () => {
          await post("advanced", { values: { model_timeout_seconds: timeout.input.value, max_attempts: attempts.input.value } });
          toast(tr("Settings saved", "设置已保存"));
        }, "ink"))));
    },
    async models(body, sid) {
      const data = await request("connections");
      if (!active(body)) return;
      const list = el("div", "settings-block"), form = el("div", "settings-block");
      const redraw = () => panels.models(body, sid);
      body.replaceChildren(list, form);
      for (const p of data.items) {
        const edit = button(tr("Configure", "配置"), async () => {
          const model = field(tr("Model", "模型"), p.model);
          const known = el("datalist"); known.id = "dusk-provider-models";
          model.input.setAttribute("list", known.id);
          const key = field("API key", "", "password"); key.input.autocomplete = "new-password";
          const details = text("", "note");
          const check = async () => {
            const found = await post("connection-models", { id: p.id });
            known.replaceChildren(...found.models.map((id) => { const opt = el("option"); opt.value = id; return opt; }));
            details.textContent = tr(`${found.models.length} available models`, `${found.models.length} 个可用模型`);
          };
          form.replaceChildren(heading(p.name), model.wrap, known, details,
            actions("", button(tr("Check connection", "检查连接"), check),
              button(tr("Use for new conversations", "用于新会话"), async () => {
                await post("connection", { operation: "activate", id: p.id, model: model.input.value }); await redraw();
              }, "ink")), disclosure(tr("Credentials", "凭据"), key.wrap,
              button(tr("Update key", "更新密钥"), async () => {
                if (!key.input.value) throw new Error("Enter an API key.");
                await post("connection", { operation: "key", id: p.id, key: key.input.value });
                key.input.value = ""; toast(tr("Key saved", "密钥已保存"));
              })),
            ...(p.id === data.active ? [text(tr("Select a different default before removing this connection.",
              "先选择其他默认连接，再移除此连接。"), "note")] : [button(tr("Remove connection…", "移除连接…"), async () => {
              if (await danger("Remove connection?", p.name, "Remove")) {
                await post("connection", { operation: "delete", id: p.id, confirm: true }); await redraw();
              }
            }, "danger")]));
          try { await check(); } catch (err) { details.textContent = err.message; }
        });
        list.append(card(p.name, p.model || p.error || "", ...(data.active === p.id ? [value(tr("Default", "默认"))] : []), edit));
      }
      const add = () => {
        const chosen = select(data.presets.map((p) => [p.id, p.name]), "openai");
        const name = field(tr("Connection name", "连接名称"), ""), address = field(tr("Address", "地址"), "", "url");
        const key = field("API key", "", "password"); key.input.autocomplete = "new-password";
        const pick = () => {
          const p = data.presets.find((p) => p.id === chosen.value);
          name.input.value = p.id; address.input.value = p.config.api_base; key.input.value = "";
        };
        chosen.addEventListener("change", pick); pick();
        form.replaceChildren(heading(tr("Add connection", "添加连接")),
          card(tr("Service", "服务"), "", chosen), name.wrap, address.wrap, key.wrap, actions("",
            button(tr("Cancel", "取消"), () => form.replaceChildren(), "quiet-btn"),
            button(tr("Save", "保存"), async () => {
              if (!name.input.value.trim() || !address.input.value.trim()) throw new Error("Enter a name and endpoint address.");
              const preset = data.presets.find((p) => p.id === chosen.value);
              await post("connection", { operation: "add", name: name.input.value, kind: preset.kind,
                address: address.input.value, key: key.input.value });
              key.input.value = ""; await redraw();
            }, "ink")));
      };
      list.prepend(heading(tr("Connections", "连接"), button(tr("Add connection", "添加连接"), add)));
      const signIn = button(tr("Sign in with ChatGPT", "使用 ChatGPT 登录"), async () => {
        const result = await post("signin");
        const link = el("a", "btn", tr("Open sign-in page", "打开登录页面"));
        link.href = result.url; link.target = "_blank"; link.rel = "noopener noreferrer";
        const refresh = actions("", button(tr("Refresh connections", "刷新连接"), redraw));
        refresh.classList.add("leading");
        form.replaceChildren(card(tr("Finish signing in in your browser", "请在浏览器中完成登录"), "", link), refresh);
      });
      const signInActions = actions("", signIn);
      signInActions.classList.add("leading");
      list.append(signInActions);
      if (!data.items.length || modelsView.adding) { add(); modelsView.adding = null; }
      else if (modelsView.advanced) {
        const index = data.items.findIndex((p) => p.id === data.active);
        list.querySelectorAll(".card button")[index < 0 ? 0 : index]?.click();
        modelsView.advanced = null;
      }
    },
    async connections(body, sid) { await panels.models(body, sid); },
    async modelConfiguration(body) { await panels.models(body, view.session); },
    async skills(body) {
      const data = await request("skills");
      if (!active(body)) return;
      // a skill's own words for what it is for, from the description line of its front matter
      const content = field("SKILL.md", "", "textarea");
      content.input.rows = 14;
      const sheet = el("div", "settings-block skill-editor");
      sheet.hidden = true;
      const edit = async (name) => {
        const node = await request("skill", { name });
        if (!active(body)) return;
        content.input.value = node.text;
        sheet.replaceChildren(heading(name), content.wrap, actions("",
          button(tr("Cancel", "取消"), () => { sheet.hidden = true; }, "quiet-btn"),
          button(tr("Save skill", "保存技能"), async () => {
            await post("skill", { name, text: content.input.value });
            await open("skills"); toast(tr("Skill saved", "技能已保存"));
          }, "ink")));
        sheet.hidden = false; content.input.focus();
      };
      const rows = data.items.map((skill) => card(skill.name, skill.description || "",
        button(tr("Edit", "编辑"), () => edit(skill.name))));
      body.replaceChildren(heading(tr("Installed skills", "已安装的技能")), ...rows,
        ...(rows.length ? [] : [el("div", "card empty", tr("No skills installed.", "没有已安装的技能。"))]), sheet);
    },
    async appearance(body) {
      body.replaceChildren();
      // the theme is kept by the server (every page and window shares it); the rest below is this browser's
      const themeNow = ["light", "dark"].includes(document.documentElement.dataset.theme)
        ? document.documentElement.dataset.theme : "system";
      const change = (key, v) => { prefs[key] = v; keep("freehand.appearance", prefs); applyAppearance(); };
      const font = select([["system", tr("System", "系统")], ["serif", tr("Serif", "衬线")],
        ["mono", tr("Monospace", "等宽")]], prefs.font, (v) => change("font", v));
      // a size to pick from a list, as in the system's own settings, not a number to type and check
      const px = Math.min(22, Math.max(12, Number(prefs.size) || 14));
      const sizes = [...new Set([12, 13, 14, 15, 16, 17, 18, 20, 22, px])].sort((a, b) => a - b);
      const fontSize = select(sizes.map((n) => [String(n), `${n} px`]), String(px), (v) => change("size", Number(v)));
      const language = select([["en", "English"], ["zh", "简体中文"]], prefs.language, (v) => change("language", v));
      font.setAttribute("aria-label", "Font"); fontSize.setAttribute("aria-label", "Font size");
      language.setAttribute("aria-label", "Language");
      body.append(el("h3", "", tr("Appearance", "外观")));
      if (desktop?.setInterface) {
        const options = [["default", tr("Default", "默认")], ["compact", tr("Compact", "紧凑")]];
        const picker = seg(options, "compact", async (choice) => {
          try {
            if (choice !== "compact") {
              keepDraft(); saveDrafts();
              if (!(await window.freehandStorage.flush())) throw new Error(tr("Could not save your draft.", "无法保存草稿。"));
            }
            await desktop.setInterface(choice);
          } catch (error) { toast(error.message); }
        });
        options.forEach(([value], i) => picker.children[i].setAttribute("aria-pressed", String(value === "compact")));
        body.append(card(tr("Interface", "界面"), tr("Switching interfaces restarts Duskcode and stops running turns.",
          "切换界面会重启 Duskcode 并停止运行中的任务。"), picker));
      }
      body.append(
        card(tr("Theme", "主题"), tr("System follows your computer's light or dark setting",
          "“系统”跟随电脑的浅色或深色设置"), seg([["system", tr("System", "系统"), "monitor"],
          ["light", tr("Light", "浅色"), "sun"], ["dark", tr("Dark", "深色"), "moon"]], themeNow, async (choice) => {
          applyTheme(choice);                           // at once, before the server has it
          try { await api("/api/settings", { key: "web_theme", value: choice, ...locationBody() }); }
          catch (err) { toast(err.message); }
          if (active(body)) open("appearance");
        })),
        card(tr("Density", "密度"), tr("Room between lines of lists and messages", "列表与消息的间距"),
          seg([["comfortable", tr("Comfortable", "舒适")], ["compact", tr("Compact", "紧凑")]], prefs.density,
            (v) => { change("density", v); open("appearance"); })),
        el("h3", "", tr("Text", "文字")),
        card(tr("Font", "字体"), tr("Of conversations and the message box", "用于对话与输入框"), font),
        card(tr("Font size", "字号"), "", fontSize),
        el("h3", "", tr("Language", "语言")),
        card(tr("Language", "语言"), tr("Of Duskcode's own words; the model answers in yours", "界面语言；模型会用你的语言回答"),
          language));
    },
    async shortcuts(body) {
      body.replaceChildren();
      const bindings = recall("freehand.keybindings", {});
      for (const [id, fallback] of Object.entries(defaultKeys)) {
        const title = { new: tr("New conversation", "新建会话"), switcher: tr("Go anywhere", "快速跳转"),
          settings: tr("Settings", "设置"), sidebar: tr("Show or hide the sidebar", "显示或隐藏侧边栏"),
          terminal: tr("Terminal", "终端"), panel: tr("Side panel", "侧边面板"), files: tr("Files", "文件"),
          git: "Git", tasks: tr("Activity", "活动"), health: tr("About", "关于") }[id] || label(id);
        const bind = button(pretty(bindings[id] || fallback), () => {
          bind.textContent = tr("Press keys…", "请按键…");
          bind.classList.add("recording");
          recordingKey = true;
          const capture = (e) => {
            e.preventDefault(); e.stopImmediatePropagation();
            if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;
            document.removeEventListener("keydown", capture, true);
            recordingKey = false;
            bind.classList.remove("recording");
            if (!active(body)) return;
            if (e.key === "Escape") { bind.textContent = pretty(bindings[id] || fallback); return; }
            const combo = chord(e);
            if (!(e.altKey || e.ctrlKey || e.metaKey) || e.key.length !== 1
              || ["Mod+Q", "Mod+W", "Mod+R", "Mod+L", "Mod+T", "Mod+C", "Mod+V", "Mod+X", "Mod+Z", "Mod+A"]
                .includes(combo)
              || Object.entries({ ...defaultKeys, ...bindings }).some(([k, v]) => k !== id && v === combo)) {
              toast("Choose a unique modified shortcut. Editing and system shortcuts are reserved.");
              bind.textContent = pretty(bindings[id] || fallback); return;
            }
            bindings[id] = combo; keep("freehand.keybindings", bindings); bind.textContent = pretty(combo); syncKeys();
          };
          document.addEventListener("keydown", capture, true);
        }, "keys-button");
        bind.dataset.combo = bindings[id] || fallback;
        bind.title = tr("Choose, then press the new keys. Esc keeps this one.", "点击后按下新的组合键，Esc 保持不变。");
        body.append(card(title, "", bind));
      }
      body.append(actions("", button(tr("Restore defaults", "恢复默认"), () => { keep("freehand.keybindings", {});
        syncKeys(); open("shortcuts"); }, "quiet-btn")));
    },
    async health(body) {
      const data = await request("health");
      if (!active(body)) return;
      const draftError = window.freehandStorage?.error;
      const help = [];
      help.push(card(tr("Diagnostics", "诊断信息"), tr("The service's state for a bug report, without your files or "
        + "keys", "用于反馈问题的服务状态，不含文件与密钥"), button(tr("Copy diagnostics", "复制诊断信息"),
        () => copy(JSON.stringify({ ...data, home: "[local user directory]", origin: location.origin,
          draft_error: window.freehandStorage?.error || null }, null, 2)))));
      help.push(card(tr("The message box", "输入框"), tr("What you are writing is saved as you type",
        "输入的内容会随时保存"), button(tr("Flush drafts", "立即保存草稿"), async () => {
        keepDraft(); saveDrafts(); await window.freehandStorage?.flush(); toast(tr("Drafts saved", "草稿已保存"));
      }), button(tr("Export current draft", "导出当前草稿"), () => {
        const blob = new Blob([JSON.stringify({ text: input.value, files: view.files, images: view.images },
          null, 2)], { type: "application/json" });
        const link = el("a"); link.href = URL.createObjectURL(blob); link.download = "duskcode-draft.json";
        link.click(); setTimeout(() => URL.revokeObjectURL(link.href), 5000);
      })));
      if (desktop?.restartService) help.push(card(tr("Restart the service", "重启服务"), tr("Running turns stop a "
        + "restart. Terminals close; conversations and drafts are kept.", "运行中的任务会阻止重启。终端会关闭，会话与草稿"
        + "会保留。"), button(tr("Restart service…", "重启服务…"), async () => {
        if (await danger("Restart local service?", "Running agent tasks block restart. Local terminals will be "
          + "closed. Conversations and saved drafts are kept.", "Restart")) {
          keepDraft(); saveDrafts(); await window.freehandStorage.flush(); await desktop.restartService();
        }
      })));
      if (desktop?.checkUpdates) help.push(card(tr("Updates", "更新"), "", button(tr("Check for updates", "检查更新"),
        async () => { const result = await desktop.checkUpdates(); toast(result.message); })));
      body.replaceChildren(el("h3", "", tr("Dusk service", "本机服务")),
        card(tr("Conversations", "会话"), "", value(String(data.threads))),
        card(tr("Messages", "消息"), "", value(String(data.messages))),
        card(tr("Database", "数据库"), "", value(size(data.database_bytes + data.wal_bytes))),
        card(tr("Artifacts", "生成文件"), "", value(size(data.artifacts_bytes))),
        card(tr("Logs", "日志"), "", value(size(data.logs_bytes))),
        ...(data.process ? [card(tr("Process memory", "进程内存"), "", value(size(data.process.resident_bytes)))] : []),
        ...(draftError ? [text(draftError, "lede warn")] : []), el("h3", "", tr("Help", "帮助")), ...help);
    },
  };

  function chord(e) {
    const key = /^Key[A-Z]$/.test(e.code || "") ? e.code.slice(3)
      : /^Digit[0-9]$/.test(e.code || "") ? e.code.slice(5) : e.key.toUpperCase();
    return [(e.ctrlKey || e.metaKey) ? "Mod" : "", e.altKey ? "Alt" : "", e.shiftKey ? "Shift" : "", key]
      .filter(Boolean).join("+");
  }
  document.addEventListener("keydown", (event) => {
    if (recordingKey || event.isComposing || dialog.open) return;
    const bindings = { ...defaultKeys, ...recall("freehand.keybindings", {}) };
    const combo = chord(event), found = Object.entries(bindings).find(([, key]) => key === combo);
    // in the terminal every key is the shell's, but the ones that hide it or the panel
    if (event.target.closest?.(".termdock") && !(found && ["terminal", "panel"].includes(found[0]))) return;
    if (found) {
      event.preventDefault(); event.stopImmediatePropagation();
      const actions = { new: clearSession, switcher: commandPalette, settings: openSettings, sidebar: toggleSide,
        terminal: () => window.freehandPanels?.terminal.toggle(), panel: () => window.freehandPanels?.togglePanel() };
      if (actions[found[0]]) actions[found[0]](); else open(found[0]);
    } else if (Object.values(defaultKeys).includes(combo)) {
      event.preventDefault(); event.stopImmediatePropagation();
    }
  }, true);
  function applyAppearance() {
    document.documentElement.lang = prefs.language === "zh" ? "zh-CN" : "en";
    document.documentElement.dataset.density = prefs.density;
    document.documentElement.dataset.font = prefs.font;
    document.documentElement.style.setProperty("--user-font-size", `${prefs.size || 14}px`);
    const translations = { "#new span": ["New conversation", "新建会话"], "#settings span": ["Settings", "设置"],
      "#conversations-heading": ["Conversations", "会话"], "#projects-heading": ["Projects", "项目"] };
    for (const [selector, labels] of Object.entries(translations)) {
      const node = document.querySelector(selector); if (node) node.textContent = tr(...labels);
    }
    input.placeholder = tr("Ask anything, or describe a task", "问个问题，或描述你想完成的任务");
    if (!view.state?.title && !$("title").isContentEditable) $("title").textContent = tr("New conversation", "新建会话");
    window.freehandLanguage?.(prefs.language);
  }
  const inbox = $("inbox");
  inbox.prepend(activityGlyph());
  inbox.addEventListener("click", () => open("tasks"));
  const storageStatus = el("button", "draft-storage-status");
  storageStatus.textContent = window.freehandStorage?.error || "";
  storageStatus.hidden = !storageStatus.textContent;
  storageStatus.setAttribute("role", "status");
  storageStatus.addEventListener("click", async () => {
    if (await window.freehandStorage.flush()) return;
    open("health");
  });
  $("dock").prepend(storageStatus);
  addEventListener("freehand-storage", (event) => {
    storageStatus.textContent = event.detail; storageStatus.hidden = !event.detail;
  });
  // Settings opening anew: Models starts from its overview, or from adding *adding* when a page asked for that
  const resetModels = (adding = null) => {
    for (const key of Object.keys(modelsView)) delete modelsView[key];
    if (adding === "advanced") modelsView.advanced = "active";     // the default connection's full editor
    else if (adding) modelsView.adding = adding;
  };
  window.freehandWorkbench = { open, render, feedback, resetModels, selected: () => selected,
    actions: () => sections.map((s) => ({
      label: label(s[0]), detail: settingsTab[s[0]] ? tr("Settings", "设置") : tr("Side panel", "侧边面板"),
      run: () => open(s[0]),
    })) };
  applyAppearance();
  syncKeys();
})();

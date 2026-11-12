// [LAYER: UI]
import type {
  AppFile,
  ChatMode,
  FileAction,
  PromptAttachment,
  SelectedElementTarget,
} from "@/types/galxai";

export interface GeneratedAppBundle {
  appName: string;
  summary: string;
  files: AppFile[];
  fileActions: FileAction[];
}

export function deriveAppName(prompt: string): string {
  const clean = prompt
    .replace(/^(build|create|make|design|generate)\s+(a|an|me\s+a|the)?\s*/i, "")
    .trim();
  const words = clean.split(/\s+/).slice(0, 4).join(" ");
  if (!words) return "Untitled App";
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export function buildPreviewHtml(
  files: AppFile[],
  previewId?: string,
  visualEditMode = false,
): string {
  const htmlFile = files.find((f) => f.path === "index.html");
  const cssFile = files.find((f) => f.path === "src/styles.css");
  const appFile = files.find((f) => f.path === "src/App.tsx");

  const rawBody = htmlFile?.content ?? '<div id="app"></div>';
  const css = cssFile?.content ?? "";
  const script = (appFile?.content ?? "").replace(/<\/script/gi, "<\\/script");
  const safeId = JSON.stringify(previewId ?? "");

  const visualEditBridge = visualEditMode
    ? `
    (function() {
      var pid = ${safeId};
      var hovered = null;
      var badge = document.createElement("div");
      badge.style.cssText = "position:fixed;z-index:99999;pointer-events:none;background:#7c3aed;color:#fff;font:600 10px/1.2 monospace;padding:2px 6px;border-radius:4px;display:none;box-shadow:0 2px 6px rgba(0,0,0,0.2);";
      document.body.appendChild(badge);
      document.addEventListener("mouseover", function(e) {
        var el = e.target;
        if (!el || el === document.body || el === document.documentElement || el === badge) return;
        if (hovered) hovered.style.outline = "";
        hovered = el;
        el.style.outline = "2px solid #7c3aed";
        el.style.outlineOffset = "2px";
        var rect = el.getBoundingClientRect();
        badge.textContent = "<" + el.tagName.toLowerCase() + ">";
        badge.style.left = Math.max(4, rect.left) + "px";
        badge.style.top = Math.max(4, rect.top - 20) + "px";
        badge.style.display = "block";
      }, true);
      document.addEventListener("mouseout", function(e) {
        if (e.target && e.target.style) { e.target.style.outline = ""; }
        badge.style.display = "none";
      }, true);
      document.addEventListener("click", function(e) {
        var el = e.target;
        if (!el || el === document.body || el === document.documentElement || el === badge) return;
        e.preventDefault();
        e.stopPropagation();
        var tag = el.tagName.toLowerCase();
        var cls = typeof el.className === "string" ? el.className.trim() : "";
        var sel = el.id ? "#" + el.id : tag + (cls ? "." + cls.split(/\\s+/).slice(0, 2).join(".") : "");
        var txt = (el.innerText || el.textContent || "").trim().slice(0, 60);
        try {
          window.parent.postMessage({
            source: "galxai-preview",
            previewId: pid,
            type: "element-selected",
            target: { tag: tag, text: txt, classes: cls, selector: sel }
          }, "*");
        } catch (_) {}
      }, true);
    })();`
    : "";

  return `<!doctype html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <script src="https://cdn.tailwindcss.com"></script>
  <style>
    body { font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif; }
    ${css}
  </style>
</head>
<body class="min-h-screen bg-slate-50 text-slate-900 antialiased">
  ${rawBody}
  <script>
    (function() {
      var pid = ${safeId};
      function emit(level, message) {
        try {
          window.parent.postMessage({ source: "galxai-preview", previewId: pid, level: level, message: String(message) }, "*");
        } catch (_) {}
      }
      ["log", "warn", "error"].forEach(function(lvl) {
        var orig = console[lvl];
        console[lvl] = function() {
          var msg = Array.prototype.slice.call(arguments).map(function(a) {
            if (typeof a === "object") { try { return JSON.stringify(a); } catch (_) { return String(a); } }
            return String(a);
          }).join(" ");
          emit(lvl, msg);
          if (orig) orig.apply(console, arguments);
        };
      });
      window.addEventListener("error", function(ev) {
        emit("error", ev.message || "Uncaught runtime error");
      });
      window.addEventListener("unhandledrejection", function(ev) {
        emit("error", "Unhandled promise rejection: " + (ev.reason && ev.reason.message ? ev.reason.message : ev.reason));
      });
    })();
    try {
      ${script}
    } catch (err) {
      try {
        window.parent.postMessage({ source: "galxai-preview", previewId: ${safeId}, level: "error", message: err && err.message ? err.message : String(err) }, "*");
      } catch (_) {}
      document.body.innerHTML = '<div style="padding:24px;font-family:monospace;color:#b91c1c;">Preview Error: ' + (err && err.message ? err.message : String(err)) + '</div>';
    }
    ${visualEditBridge}
  </script>
</body>
</html>`;
}

export function generateAppFromPrompt(
  prompt: string,
  mode: ChatMode,
  existingFiles?: AppFile[],
  targetElement?: SelectedElementTarget | null,
  options?: {
    knowledge?: string;
    attachments?: PromptAttachment[];
  },
): GeneratedAppBundle {
  const knowledge = options?.knowledge?.trim() ?? "";
  const attachments = options?.attachments ?? [];
  const combinedPrompt = [prompt, knowledge].filter(Boolean).join("\n");
  const lower = combinedPrompt.toLowerCase();

  let bundle: GeneratedAppBundle;

  // If iterating on an existing app, apply targeted mutations
  if (existingFiles && existingFiles.length > 0 && mode === "build") {
    bundle = mutateExistingApp(prompt, existingFiles, targetElement, knowledge);
  } else if (lower.includes("kanban") || lower.includes("task") || lower.includes("board")) {
    bundle = buildKanbanApp(prompt);
  } else if (lower.includes("analytics") || lower.includes("dashboard") || lower.includes("metrics")) {
    bundle = buildAnalyticsApp(prompt);
  } else if (lower.includes("habit") || lower.includes("tracker") || lower.includes("focus")) {
    bundle = buildHabitTrackerApp(prompt);
  } else if (lower.includes("landing") || lower.includes("saas") || lower.includes("pricing")) {
    bundle = buildSaasLandingApp(prompt);
  } else {
    bundle = buildCustomPromptApp(prompt);
  }

  const contextNotes: string[] = [];
  if (knowledge) contextNotes.push("Applied Project Knowledge instructions.");
  if (attachments.length > 0) {
    contextNotes.push(
      `Included ${attachments.length} attachment${attachments.length === 1 ? "" : "s"} (${attachments.map((a) => a.name).join(", ")}).`,
    );
  }
  if (contextNotes.length > 0) {
    bundle = {
      ...bundle,
      summary: `${bundle.summary}\n\n${contextNotes.join(" ")}`,
    };
  }
  return bundle;
}

function mutateExistingApp(
  prompt: string,
  existingFiles: AppFile[],
  targetElement?: SelectedElementTarget | null,
  knowledge?: string,
): GeneratedAppBundle {
  const lower = `${prompt} ${knowledge ?? ""}`.toLowerCase();
  const nextFiles = existingFiles.map((f) => ({ ...f }));
  const actions: FileAction[] = [];

  const cssFile = nextFiles.find((f) => f.path === "src/styles.css");
  const htmlFile = nextFiles.find((f) => f.path === "index.html");
  const appFile = nextFiles.find((f) => f.path === "src/App.tsx");

  if (targetElement && cssFile) {
    const sel = targetElement.selector || targetElement.tag;
    const extraCss =
      lower.includes("larger") || lower.includes("bigger")
        ? `${sel} { font-size: 1.125rem !important; padding: 0.625rem 1.25rem !important; }`
        : lower.includes("pill") || lower.includes("round")
          ? `${sel} { border-radius: 9999px !important; }`
          : `${sel} { outline: 2px solid #7c3aed; outline-offset: 2px; transition: all 0.15s ease; }`;
    cssFile.content += `\n/* Visual Edit: ${sel} */\n${extraCss}`;
    actions.push({
      path: "src/styles.css",
      action: "updated",
      summary: `Targeted visual edit on <${targetElement.tag}> (${sel})`,
    });
  }

  if (lower.includes("dark") && htmlFile && cssFile) {
    cssFile.content += `\nbody { background: #0f172a !important; color: #f8fafc !important; }\n.card-surface { background: #1e293b !important; border-color: #334155 !important; color: #f8fafc !important; }`;
    actions.push({
      path: "src/styles.css",
      action: "updated",
      summary: "Applied dark mode surface tokens and contrast adjustments",
    });
  } else if (
    (lower.includes("emerald") || lower.includes("green") || lower.includes("teal")) &&
    cssFile
  ) {
    cssFile.content += `\n.accent-btn { background: #059669 !important; }\n.accent-badge { background: #d1fae5 !important; color: #065f46 !important; }`;
    actions.push({
      path: "src/styles.css",
      action: "updated",
      summary: "Updated primary accent palette to emerald",
    });
  } else if (htmlFile && appFile) {
    // Inject a clean live banner/widget reflecting the requested feature
    const featureNote = prompt.trim().slice(0, 90);
    if (!htmlFile.content.includes("id=\"custom-feature-bar\"")) {
      htmlFile.content = htmlFile.content.replace(
        "<main",
        `<div id="custom-feature-bar" class="mx-auto max-w-6xl px-6 pt-4"><div class="flex items-center justify-between rounded-xl border border-indigo-200 bg-indigo-50/80 px-4 py-2.5 text-xs text-indigo-900"><span><strong>Added:</strong> ${escapeHtml(featureNote)}</span><button onclick="this.parentElement.remove()" class="text-indigo-600 hover:underline">Dismiss</button></div></div>\n  <main`,
      );
      actions.push({
        path: "index.html",
        action: "updated",
        summary: `Added requested feature: ${featureNote}`,
      });
    } else {
      appFile.content += `\n// Iteration: ${featureNote}\n`;
      actions.push({
        path: "src/App.tsx",
        action: "updated",
        summary: `Refined component logic for: ${featureNote}`,
      });
    }
  }

  if (actions.length === 0) {
    actions.push({
      path: "src/App.tsx",
      action: "updated",
      summary: "Applied requested layout and interaction updates",
    });
  }

  return {
    appName: deriveAppName(prompt),
    summary: `Updated your app based on **"${prompt.trim()}"**. The live preview has been refreshed with the latest checkpoint.`,
    files: nextFiles,
    fileActions: actions,
  };
}

function buildKanbanApp(prompt: string): GeneratedAppBundle {
  const files: AppFile[] = [
    {
      path: "index.html",
      language: "html",
      content: `<div class="min-h-screen bg-slate-50">
  <header class="border-b border-slate-200 bg-white px-6 py-4">
    <div class="mx-auto flex max-w-6xl items-center justify-between">
      <div>
        <h1 class="text-lg font-semibold text-slate-900">Sprint Board</h1>
        <p class="text-xs text-slate-500">Click any card to advance its status</p>
      </div>
      <form id="add-task-form" class="flex items-center gap-2">
        <input id="task-input" type="text" placeholder="New task..." class="rounded-lg border border-slate-200 px-3 py-1.5 text-sm focus:border-indigo-500 focus:outline-none" />
        <button type="submit" class="accent-btn rounded-lg bg-indigo-600 px-3.5 py-1.5 text-sm font-medium text-white hover:bg-indigo-700">Add Task</button>
      </form>
    </div>
  </header>
  <main class="mx-auto grid max-w-6xl grid-cols-1 gap-4 p-6 md:grid-cols-3" id="board"></main>
</div>`,
    },
    {
      path: "src/styles.css",
      language: "css",
      content: `.task-card { transition: transform 0.15s ease, box-shadow 0.15s ease; }
.task-card:hover { transform: translateY(-1px); box-shadow: 0 4px 12px rgba(15, 23, 42, 0.06); }`,
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      content: `const columns = ["Todo", "In Progress", "Done"];
let tasks = [
  { id: 1, title: "Design federated routing schema", tag: "Core", col: "Todo" },
  { id: 2, title: "Wire SSE Last-Event-ID replay", tag: "Infra", col: "In Progress" },
  { id: 3, title: "Verify JoyRide cache isolation", tag: "Security", col: "Done" },
];

function render() {
  const board = document.getElementById("board");
  board.innerHTML = columns.map(col => {
    const items = tasks.filter(t => t.col === col);
    return \`<div class="card-surface rounded-xl border border-slate-200 bg-white p-4">
      <div class="mb-3 flex items-center justify-between">
        <span class="text-xs font-semibold uppercase tracking-wider text-slate-500">\${col}</span>
        <span class="rounded-full bg-slate-100 px-2 py-0.5 text-xs font-medium text-slate-600">\${items.length}</span>
      </div>
      <div class="space-y-2.5">
        \${items.map(t => \`
          <button onclick="advanceTask(\${t.id})" class="task-card card-surface w-full rounded-lg border border-slate-200 bg-slate-50/70 p-3 text-left">
            <div class="text-sm font-medium text-slate-800">\${t.title}</div>
            <div class="mt-2 flex items-center justify-between">
              <span class="accent-badge rounded bg-indigo-50 px-2 py-0.5 text-[11px] font-medium text-indigo-700">\${t.tag}</span>
              <span class="text-[11px] text-slate-400">Click to move →</span>
            </div>
          </button>
        \`).join("")}
      </div>
    </div>\`;
  }).join("");
}

window.advanceTask = function(id) {
  tasks = tasks.map(t => {
    if (t.id !== id) return t;
    const nextIdx = (columns.indexOf(t.col) + 1) % columns.length;
    return { ...t, col: columns[nextIdx] };
  });
  render();
};

document.getElementById("add-task-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const input = document.getElementById("task-input");
  if (!input.value.trim()) return;
  tasks.unshift({ id: Date.now(), title: input.value.trim(), tag: "Feature", col: "Todo" });
  input.value = "";
  render();
});

render();`,
    },
  ];

  return {
    appName: deriveAppName(prompt),
    summary:
      "Created an interactive **Kanban Sprint Board** with three status columns, click-to-advance cards, and live task creation.",
    files,
    fileActions: [
      { path: "index.html", action: "created", summary: "Header, add-task form, and 3-column board layout" },
      { path: "src/App.tsx", action: "created", summary: "Interactive task state, column transitions, and form handler" },
      { path: "src/styles.css", action: "created", summary: "Card hover elevation and transitions" },
    ],
  };
}

function buildAnalyticsApp(prompt: string): GeneratedAppBundle {
  const files: AppFile[] = [
    {
      path: "index.html",
      language: "html",
      content: `<div class="min-h-screen bg-slate-50 p-6">
  <div class="mx-auto max-w-5xl space-y-6">
    <header class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-xl font-semibold text-slate-900">Inference Analytics</h1>
        <p class="text-xs text-slate-500">Live throughput, latency, and token efficiency</p>
      </div>
      <div class="flex rounded-lg border border-slate-200 bg-white p-1 text-xs" id="range-tabs"></div>
    </header>
    <main class="grid grid-cols-1 gap-4 sm:grid-cols-3" id="kpis"></main>
    <section class="card-surface rounded-xl border border-slate-200 bg-white p-5">
      <div class="mb-4 flex items-center justify-between">
        <span class="text-sm font-medium text-slate-800">Requests by Hour</span>
        <span class="accent-badge rounded-full bg-indigo-50 px-2.5 py-0.5 text-xs font-medium text-indigo-700" id="peak-label"></span>
      </div>
      <div id="chart" class="flex h-40 items-end gap-2"></div>
    </section>
  </div>
</div>`,
    },
    {
      path: "src/styles.css",
      language: "css",
      content: `.bar { transition: height 0.25s ease, opacity 0.15s ease; }
.bar:hover { opacity: 0.85; }`,
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      content: `const datasets = {
  "24h": { reqs: "14,820", latency: "142 ms", savings: "38.4%", bars: [35, 52, 48, 74, 88, 62, 95, 81, 67, 90, 72, 84] },
  "7d": { reqs: "98,410", latency: "156 ms", savings: "41.2%", bars: [60, 72, 68, 82, 91, 86, 94, 78, 88, 96, 89, 92] },
  "30d": { reqs: "412,900", latency: "149 ms", savings: "44.0%", bars: [45, 58, 64, 70, 76, 82, 85, 88, 91, 93, 95, 98] },
};
let activeRange = "24h";

function render() {
  const data = datasets[activeRange];
  document.getElementById("range-tabs").innerHTML = Object.keys(datasets).map(r => \`
    <button onclick="setRange('\${r}')" class="rounded-md px-3 py-1 font-medium \${r === activeRange ? 'accent-btn bg-indigo-600 text-white' : 'text-slate-600 hover:text-slate-900'}">\${r}</button>
  \`).join("");

  document.getElementById("kpis").innerHTML = [
    { label: "Total Requests", value: data.reqs, delta: "+12.4%" },
    { label: "P50 Latency", value: data.latency, delta: "-8 ms" },
    { label: "JoyRide Savings", value: data.savings, delta: "Cached" },
  ].map(k => \`
    <div class="card-surface rounded-xl border border-slate-200 bg-white p-4">
      <div class="text-xs text-slate-500">\${k.label}</div>
      <div class="mt-1 flex items-baseline justify-between">
        <span class="text-2xl font-semibold text-slate-900">\${k.value}</span>
        <span class="text-xs font-medium text-emerald-600">\${k.delta}</span>
      </div>
    </div>
  \`).join("");

  document.getElementById("peak-label").textContent = "Peak: " + Math.max(...data.bars) + "% load";
  document.getElementById("chart").innerHTML = data.bars.map(v => \`
    <div class="flex-1 flex flex-col items-center gap-1 h-full justify-end">
      <div class="bar accent-btn w-full rounded-t-md bg-indigo-500" style="height:\${v}%"></div>
    </div>
  \`).join("");
}

window.setRange = function(r) { activeRange = r; render(); };
render();`,
    },
  ];

  return {
    appName: deriveAppName(prompt),
    summary:
      "Built an interactive **Inference Analytics Dashboard** with timeframe switching (`24h`, `7d`, `30d`), KPI cards, and a responsive bar chart.",
    files,
    fileActions: [
      { path: "index.html", action: "created", summary: "Dashboard header, KPI grid, and chart container" },
      { path: "src/App.tsx", action: "created", summary: "Timeframe state and dynamic bar chart rendering" },
      { path: "src/styles.css", action: "created", summary: "Smooth bar height transitions" },
    ],
  };
}

function buildHabitTrackerApp(prompt: string): GeneratedAppBundle {
  const files: AppFile[] = [
    {
      path: "index.html",
      language: "html",
      content: `<div class="min-h-screen bg-slate-50 p-6">
  <div class="mx-auto max-w-xl space-y-5">
    <header class="flex items-center justify-between">
      <div>
        <h1 class="text-xl font-semibold text-slate-900">Daily Focus & Habits</h1>
        <p class="text-xs text-slate-500" id="progress-text">0 of 0 completed today</p>
      </div>
      <div class="accent-badge rounded-full bg-indigo-50 px-3 py-1 text-xs font-semibold text-indigo-700" id="pct-badge">0%</div>
    </header>
    <form id="habit-form" class="flex gap-2">
      <input id="habit-input" type="text" placeholder="Add a daily habit..." class="flex-1 rounded-xl border border-slate-200 bg-white px-3.5 py-2 text-sm focus:border-indigo-500 focus:outline-none" />
      <button type="submit" class="accent-btn rounded-xl bg-indigo-600 px-4 py-2 text-sm font-medium text-white hover:bg-indigo-700">Add</button>
    </form>
    <main id="habit-list" class="space-y-2.5"></main>
  </div>
</div>`,
    },
    {
      path: "src/styles.css",
      language: "css",
      content: `.habit-done { text-decoration: line-through; opacity: 0.65; }`,
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      content: `let habits = [
  { id: 1, name: "Review federated shard health", streak: 6, done: true },
  { id: 2, name: "Ship one focused PR before noon", streak: 12, done: false },
  { id: 3, name: "20 min deep reading", streak: 4, done: false },
];

function render() {
  const doneCount = habits.filter(h => h.done).length;
  const pct = habits.length ? Math.round((doneCount / habits.length) * 100) : 0;
  document.getElementById("progress-text").textContent = \`\${doneCount} of \${habits.length} completed today\`;
  document.getElementById("pct-badge").textContent = pct + "%";

  document.getElementById("habit-list").innerHTML = habits.map(h => \`
    <button onclick="toggleHabit(\${h.id})" class="card-surface flex w-full items-center justify-between rounded-xl border border-slate-200 bg-white px-4 py-3 text-left hover:border-indigo-300">
      <div class="flex items-center gap-3">
        <span class="flex h-5 w-5 items-center justify-center rounded-md border \${h.done ? 'accent-btn border-indigo-600 bg-indigo-600 text-white' : 'border-slate-300'}">\${h.done ? '✓' : ''}</span>
        <span class="text-sm font-medium \${h.done ? 'habit-done' : 'text-slate-800'}">\${h.name}</span>
      </div>
      <span class="text-xs text-slate-400">\${h.streak}d streak</span>
    </button>
  \`).join("");
}

window.toggleHabit = function(id) {
  habits = habits.map(h => h.id === id ? { ...h, done: !h.done, streak: h.done ? h.streak - 1 : h.streak + 1 } : h);
  render();
};

document.getElementById("habit-form").addEventListener("submit", (e) => {
  e.preventDefault();
  const input = document.getElementById("habit-input");
  if (!input.value.trim()) return;
  habits.push({ id: Date.now(), name: input.value.trim(), streak: 1, done: false });
  input.value = "";
  render();
});

render();`,
    },
  ];

  return {
    appName: deriveAppName(prompt),
    summary:
      "Created an interactive **Daily Focus & Habit Tracker** with live completion percentage, streak counters, and habit creation.",
    files,
    fileActions: [
      { path: "index.html", action: "created", summary: "Progress header, habit form, and checklist container" },
      { path: "src/App.tsx", action: "created", summary: "Habit toggle, streak tracking, and percentage calculation" },
      { path: "src/styles.css", action: "created", summary: "Completed state styling" },
    ],
  };
}

function buildSaasLandingApp(prompt: string): GeneratedAppBundle {
  const files: AppFile[] = [
    {
      path: "index.html",
      language: "html",
      content: `<div class="min-h-screen bg-white text-slate-900">
  <nav class="mx-auto flex max-w-5xl items-center justify-between px-6 py-5">
    <span class="text-base font-semibold tracking-tight">Helios Cloud</span>
    <div class="flex items-center gap-4 text-sm text-slate-600">
      <a href="#features" class="hover:text-slate-900">Features</a>
      <a href="#pricing" class="hover:text-slate-900">Pricing</a>
      <button class="accent-btn rounded-lg bg-indigo-600 px-3.5 py-1.5 text-xs font-medium text-white">Get Started</button>
    </div>
  </nav>
  <main class="mx-auto max-w-5xl px-6 py-14 text-center space-y-12">
    <section class="space-y-4">
      <span class="accent-badge inline-block rounded-full bg-indigo-50 px-3 py-1 text-xs font-medium text-indigo-700">Federated Inference Fabric</span>
      <h1 class="mx-auto max-w-2xl text-4xl font-semibold tracking-tight text-slate-900">Ship AI apps with calm, predictable infrastructure.</h1>
      <p class="mx-auto max-w-xl text-base text-slate-500">Route across OpenAI, Anthropic, and Gemini shards with durable SSE replay and zero vendor lock-in.</p>
    </section>
    <section id="pricing" class="space-y-5">
      <div class="inline-flex items-center gap-2 rounded-full border border-slate-200 p-1 text-xs" id="billing-toggle"></div>
      <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 text-left" id="plans"></div>
    </section>
  </main>
</div>`,
    },
    {
      path: "src/styles.css",
      language: "css",
      content: `html { scroll-behavior: smooth; }`,
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      content: `let annual = true;
function render() {
  document.getElementById("billing-toggle").innerHTML = \`
    <button onclick="setBilling(false)" class="rounded-full px-3 py-1 \${!annual ? 'accent-btn bg-indigo-600 text-white' : 'text-slate-600'}">Monthly</button>
    <button onclick="setBilling(true)" class="rounded-full px-3 py-1 \${annual ? 'accent-btn bg-indigo-600 text-white' : 'text-slate-600'}">Annual (Save 20%)</button>
  \`;
  const proPrice = annual ? "$24" : "$30";
  document.getElementById("plans").innerHTML = [
    { name: "Starter", price: "$0", desc: "Bring your own keys & local fabric.", items: ["3 Provider Shards", "R2 Event Replay", "Community Support"] },
    { name: "Pro Fabric", price: proPrice, desc: "Multi-region pools & JoyRide caching.", items: ["Unlimited Shards", "Single-Flight Coalescing", "Priority Routing"] },
  ].map(p => \`
    <div class="card-surface rounded-2xl border border-slate-200 bg-slate-50/50 p-6 space-y-4">
      <div class="flex items-baseline justify-between">
        <span class="text-base font-semibold">\${p.name}</span>
        <span class="text-2xl font-semibold">\${p.price}<span class="text-xs font-normal text-slate-500">/mo</span></span>
      </div>
      <p class="text-sm text-slate-500">\${p.desc}</p>
      <ul class="space-y-1.5 text-xs text-slate-700">\${p.items.map(i => \`<li>✓ \${i}</li>\`).join("")}</ul>
    </div>
  \`).join("");
}
window.setBilling = function(v) { annual = v; render(); };
render();`,
    },
  ];

  return {
    appName: deriveAppName(prompt),
    summary:
      "Created a clean **SaaS Landing Page** with a hero section and an interactive Monthly/Annual pricing toggle.",
    files,
    fileActions: [
      { path: "index.html", action: "created", summary: "Navbar, hero section, and pricing layout" },
      { path: "src/App.tsx", action: "created", summary: "Interactive monthly/annual billing state" },
      { path: "src/styles.css", action: "created", summary: "Smooth anchor scrolling" },
    ],
  };
}

function buildCustomPromptApp(prompt: string): GeneratedAppBundle {
  const title = deriveAppName(prompt);
  const safeTitle = escapeHtml(title);
  const safePrompt = escapeHtml(prompt.trim());

  const files: AppFile[] = [
    {
      path: "index.html",
      language: "html",
      content: `<div class="min-h-screen bg-slate-50 p-6">
  <div class="mx-auto max-w-3xl space-y-6">
    <header class="card-surface rounded-2xl border border-slate-200 bg-white p-6">
      <span class="accent-badge inline-block rounded-full bg-indigo-50 px-2.5 py-0.5 text-[11px] font-medium text-indigo-700">Generated by GALXAI</span>
      <h1 class="mt-2 text-2xl font-semibold tracking-tight text-slate-900">${safeTitle}</h1>
      <p class="mt-1 text-sm text-slate-500">${safePrompt}</p>
    </header>
    <main class="card-surface rounded-2xl border border-slate-200 bg-white p-6 space-y-4">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-medium text-slate-800">Interactive Workspace</h2>
        <button id="add-item-btn" class="accent-btn rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-medium text-white hover:bg-indigo-700">+ Add Entry</button>
      </div>
      <div id="items" class="space-y-2"></div>
    </main>
  </div>
</div>`,
    },
    {
      path: "src/styles.css",
      language: "css",
      content: `.entry-row { transition: background-color 0.15s ease; }`,
    },
    {
      path: "src/App.tsx",
      language: "tsx",
      content: `let entries = [
  { id: 1, title: "Primary module initialized", status: "Active" },
  { id: 2, title: "Ready for iterative prompt updates", status: "Ready" },
];

function render() {
  document.getElementById("items").innerHTML = entries.map(item => \`
    <div class="entry-row flex items-center justify-between rounded-xl border border-slate-200 px-4 py-3 hover:bg-slate-50">
      <span class="text-sm font-medium text-slate-800">\${item.title}</span>
      <span class="accent-badge rounded-full bg-indigo-50 px-2.5 py-0.5 text-xs font-medium text-indigo-700">\${item.status}</span>
    </div>
  \`).join("");
}

document.getElementById("add-item-btn").addEventListener("click", () => {
  entries.push({ id: Date.now(), title: "New entry #" + (entries.length + 1), status: "Active" });
  render();
});

render();`,
    },
  ];

  return {
    appName: title,
    summary: `Scaffolded **${title}** with interactive state and clean responsive styling. Ask follow-up questions in the chat to add features, change colors, or refine the layout.`,
    files,
    fileActions: [
      { path: "index.html", action: "created", summary: "App shell, header, and workspace card" },
      { path: "src/App.tsx", action: "created", summary: "Interactive entry state and event handlers" },
      { path: "src/styles.css", action: "created", summary: "Base surface and row transitions" },
    ],
  };
}

function escapeHtml(str: string): string {
  return str
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}


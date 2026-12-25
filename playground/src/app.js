import { loadWasm, writeUtf8, readUtf8 } from "./wasm.js";

let wasm = null;
let EXAMPLES = [];
let LESSONS = [];
let AI_PROMPT_TEMPLATE = "";
let AI_INTRO = "";
let AI_TIPS = [];

const STORAGE_KEYS = {
  theme: "vilok-pg-theme",
  fontSize: "vilok-pg-font-size",
  autosave: "vilok-pg-autosave",
  draft: "vilok-pg-draft",
  progress: "vilok-pg-progress"
};

const els = {
  workspace: document.getElementById("workspace"),
  exampleSelect: document.getElementById("exampleSelect"),
  checkBtn: document.getElementById("checkBtn"),
  runBtn: document.getElementById("runBtn"),
  stopBtn: document.getElementById("stopBtn"),
  themeBtn: document.getElementById("themeBtn"),
  settingsBtn: document.getElementById("settingsBtn"),
  settingsPanel: document.getElementById("settingsPanel"),
  fontSizeRange: document.getElementById("fontSizeRange"),
  fontSizeValue: document.getElementById("fontSizeValue"),
  autosaveToggle: document.getElementById("autosaveToggle"),
  clearDraftBtn: document.getElementById("clearDraftBtn"),
  clearProgressBtn: document.getElementById("clearProgressBtn"),
  findBtn: document.getElementById("findBtn"),
  findBar: document.getElementById("findBar"),
  findInput: document.getElementById("findInput"),
  findNextBtn: document.getElementById("findNextBtn"),
  findStatus: document.getElementById("findStatus"),
  findCloseBtn: document.getElementById("findCloseBtn"),
  copyCodeBtn: document.getElementById("copyCodeBtn"),
  downloadBtn: document.getElementById("downloadBtn"),
  resetExampleBtn: document.getElementById("resetExampleBtn"),
  clearEditorBtn: document.getElementById("clearEditorBtn"),
  gutter: document.getElementById("gutter"),
  highlightLayer: document.getElementById("highlightLayer"),
  highlightCode: document.getElementById("highlightCode"),
  codeEditor: document.getElementById("codeEditor"),
  cursorStatus: document.getElementById("cursorStatus"),
  engineStatus: document.getElementById("engineStatus"),
  terminal: document.getElementById("terminal"),
  copyOutputBtn: document.getElementById("copyOutputBtn"),
  clearOutputBtn: document.getElementById("clearOutputBtn"),
  inputLines: document.getElementById("inputLines"),
  panelLearn: document.getElementById("panelLearn"),
  panelGallery: document.getElementById("panelGallery"),
  panelAi: document.getElementById("panelAi")
};

let worker = null;
let reqId = 0;
let activeReqId = null;
let isRunning = false;
let currentExample = null;
let dirty = false;
let errorLine = null;
let completedLessons = new Set();
let outputHistory = [];
let findIndex = -1;

function loadStorage() {
  const theme = localStorage.getItem(STORAGE_KEYS.theme);
  if (theme === "light" || theme === "dark") {
    document.documentElement.dataset.theme = theme;
  }

  const size = Number(localStorage.getItem(STORAGE_KEYS.fontSize));
  if (Number.isFinite(size) && size >= 12 && size <= 22) {
    applyFontSize(size);
  }

  const autosave = localStorage.getItem(STORAGE_KEYS.autosave);
  els.autosaveToggle.checked = autosave !== "false";

  try {
    const raw = localStorage.getItem(STORAGE_KEYS.progress);
    if (raw) {
      const arr = JSON.parse(raw);
      if (Array.isArray(arr)) completedLessons = new Set(arr);
    }
  } catch {
    completedLessons = new Set();
  }
}

function saveProgress() {
  localStorage.setItem(STORAGE_KEYS.progress, JSON.stringify([...completedLessons]));
}

function applyFontSize(size) {
  document.documentElement.style.setProperty("--editor-size", `${size}px`);
  els.fontSizeRange.value = String(size);
  els.fontSizeValue.textContent = `${size}px`;
  localStorage.setItem(STORAGE_KEYS.fontSize, String(size));
}

function spawnWorker() {
  if (worker) {
    worker.terminate();
  }
  worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  worker.addEventListener("message", handleWorkerMessage);
  worker.addEventListener("error", (err) => {
    setRunning(false);
    setEngineStatus("Engine error", true);
    appendTerm("term-error", `Worker error: ${err.message}`);
  });
  setEngineStatus("Loading WebAssembly…");
  worker.postMessage({ id: ++reqId, action: "init" });
}

function setEngineStatus(text, isError = false) {
  els.engineStatus.textContent = text;
  els.engineStatus.style.color = isError ? "var(--danger)" : "var(--accent)";
}

function setRunning(running) {
  isRunning = running;
  els.runBtn.disabled = running;
  els.checkBtn.disabled = running;
  els.stopBtn.disabled = !running;
}

function handleWorkerMessage(event) {
  const { id, action, ok, output, message } = event.data || {};
  if (action === "init") {
    if (ok) setEngineStatus("Rust/WASM ready");
    else setEngineStatus(message || "WASM failed to load", true);
    return;
  }

  if (id !== activeReqId) return;
  activeReqId = null;
  setRunning(false);

  if (action === "check") {
    if (ok) {
      errorLine = null;
      appendTerm("term-ok", message || "Check passed. No steps ran.");
    } else {
      setErrorFromMessage(message);
      appendTerm("term-error", message, extractErrorLine(message));
    }
    maybeHintMarkdownFences(els.codeEditor.value);
    renderEditor();
    return;
  }

  if (action === "run") {
    if (output) {
      appendTerm("term-output", output.replace(/\n$/, ""));
    }
    if (ok) {
      errorLine = null;
      appendTerm("term-ok", "Program finished.");
    } else {
      setErrorFromMessage(message);
      appendTerm("term-error", message, extractErrorLine(message));
      maybeHintMarkdownFences(els.codeEditor.value);
    }
    renderEditor();
  }
}

function maybeHintMarkdownFences(source) {
  if (/^\s*```/m.test(source)) {
    appendTerm(
      "term-status",
      "Tip: This code contains Markdown code fences (```). Remove those lines if you pasted from an AI chat."
    );
  }
}

function extractErrorLine(message) {
  const match = String(message || "").match(/^Line (\d+):/);
  return match ? Number(match[1]) : null;
}

function setErrorFromMessage(message) {
  errorLine = extractErrorLine(message);
}

function appendTerm(cls, text, jumpLine = null) {
  outputHistory.push(text);
  const el = document.createElement("div");
  el.className = `term-line ${cls}`;
  el.textContent = text;

  if (jumpLine !== null) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "term-jump";
    btn.textContent = `Jump to line ${jumpLine}`;
    btn.addEventListener("click", () => jumpToLine(jumpLine));
    el.appendChild(document.createElement("br"));
    el.appendChild(btn);
  }

  els.terminal.appendChild(el);
  els.terminal.scrollTop = els.terminal.scrollHeight;
}

function clearOutput() {
  outputHistory = [];
  els.terminal.replaceChildren();
}

function getCurrentLineNumber() {
  const pos = els.codeEditor.selectionStart || 0;
  return els.codeEditor.value.slice(0, pos).split("\n").length;
}

function updateCursorStatus() {
  const pos = els.codeEditor.selectionStart || 0;
  const before = els.codeEditor.value.slice(0, pos);
  const lines = before.split("\n");
  els.cursorStatus.textContent = `Ln ${lines.length}, Col ${lines[lines.length - 1].length + 1}`;
}

function readResult(exports) {
  return readUtf8(exports, exports.vilok_result_ptr(), exports.vilok_result_len());
}

function tokenizeLine(line) {
  if (!wasm) return [{ type: "plain", text: line }];
  const buf = writeUtf8(wasm, line);
  if (!buf) return [{ type: "plain", text: line }];
  try {
    wasm.vilok_tokenize_line(buf.ptr, buf.len);
    return JSON.parse(readResult(wasm)).map(([type, text]) => ({ type, text }));
  } catch {
    return [{ type: "plain", text: line }];
  } finally {
    wasm.vilok_dealloc(buf.ptr, buf.len);
  }
}

function shouldIndentLine(line) {
  if (!wasm) return false;
  const buf = writeUtf8(wasm, line);
  if (!buf) return false;
  try {
    return wasm.vilok_should_indent(buf.ptr, buf.len) === 1;
  } finally {
    wasm.vilok_dealloc(buf.ptr, buf.len);
  }
}

function renderEditor() {
  const lines = els.codeEditor.value.split("\n");
  const activeLine = getCurrentLineNumber();

  const gutterFrag = document.createDocumentFragment();
  const codeFrag = document.createDocumentFragment();

  lines.forEach((line, idx) => {
    const ln = idx + 1;
    const g = document.createElement("span");
    g.className = "gutter-line";
    if (ln === activeLine) g.classList.add("active");
    if (ln === errorLine) g.classList.add("error");
    g.textContent = String(ln);
    gutterFrag.appendChild(g);

    const row = document.createElement("span");
    row.className = "code-line";
    if (ln === activeLine) row.classList.add("active");
    if (ln === errorLine) row.classList.add("error");

    const tokens = tokenizeLine(line);
    if (tokens.length === 0) {
      row.appendChild(document.createTextNode("\n"));
    } else {
      for (const tok of tokens) {
        if (tok.type === "plain") {
          row.appendChild(document.createTextNode(tok.text));
        } else {
          const span = document.createElement("span");
          span.className = `tok-${tok.type}`;
          span.textContent = tok.text;
          row.appendChild(span);
        }
      }
      row.appendChild(document.createTextNode("\n"));
    }
    codeFrag.appendChild(row);
  });

  els.gutter.replaceChildren(gutterFrag);
  els.highlightCode.replaceChildren(codeFrag);
  syncScroll();
  updateCursorStatus();
}

function syncScroll() {
  els.highlightLayer.scrollTop = els.codeEditor.scrollTop;
  els.highlightLayer.scrollLeft = els.codeEditor.scrollLeft;
  els.gutter.scrollTop = els.codeEditor.scrollTop;
}

function jumpToLine(lineNum) {
  const lines = els.codeEditor.value.split("\n");
  const target = Math.max(1, Math.min(lineNum, lines.length));
  let offset = 0;
  for (let i = 0; i < target - 1; i++) {
    offset += lines[i].length + 1;
  }
  els.codeEditor.focus();
  els.codeEditor.setSelectionRange(offset, offset + lines[target - 1].length);
  switchMobilePane("editor");
  renderEditor();
}

function switchMobilePane(name) {
  els.workspace.dataset.mobilePane = name;
  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.mobilePane === name);
  });
}

function maybeConfirmReplace() {
  if (!dirty) return true;
  return window.confirm("Replace your unsaved edits with the selected program?");
}

function loadCodeIntoEditor(item, skipConfirm = false) {
  if (!skipConfirm && !maybeConfirmReplace()) return;
  currentExample = item;
  els.codeEditor.value = item.code;
  els.inputLines.value = item.defaultInput || "";
  dirty = false;
  errorLine = null;
  if (els.autosaveToggle.checked) {
    localStorage.setItem(STORAGE_KEYS.draft, item.code);
  }
  clearOutput();
  appendTerm("term-status", `Loaded "${item.title}". Click Check or Run.`);
  renderEditor();
  switchMobilePane("editor");
}

function runAction(action) {
  if (isRunning) return;
  if (!worker) spawnWorker();
  const source = els.codeEditor.value;
  const input = els.inputLines.value;
  clearOutput();
  setRunning(true);
  activeReqId = ++reqId;

  if (action === "run" && input.trim().length > 0) {
    appendTerm("term-input", `Input lines:\n${input}`);
  }
  appendTerm("term-status", action === "check" ? "Checking program…" : "Running program…");

  worker.postMessage({ id: activeReqId, action, source, input });
  if (window.matchMedia("(max-width: 960px)").matches) {
    switchMobilePane("output");
  }
}

function stopExecution() {
  if (!isRunning) return;
  activeReqId = null;
  setRunning(false);
  spawnWorker();
  appendTerm("term-status", "Execution stopped. Worker restarted cleanly.");
}

function populateSelect() {
  const frag = document.createDocumentFragment();
  for (const ex of EXAMPLES) {
    const opt = document.createElement("option");
    opt.value = ex.id;
    opt.textContent = ex.title;
    frag.appendChild(opt);
  }
  els.exampleSelect.replaceChildren(frag);
}

function renderLessons() {
  const frag = document.createDocumentFragment();
  for (const lesson of LESSONS) {
    const card = document.createElement("article");
    card.className = "res-item";
    const isDone = completedLessons.has(lesson.id);
    if (isDone) card.classList.add("done");

    const title = document.createElement("h3");
    title.className = "res-title";
    const label = document.createElement("span");
    label.textContent = `${lesson.id}. ${lesson.title}`;
    title.appendChild(label);
    if (isDone) {
      const badge = document.createElement("span");
      badge.className = "badge-done";
      badge.textContent = "Done";
      title.appendChild(badge);
    }

    const desc = document.createElement("p");
    desc.className = "res-desc";
    desc.textContent = `${lesson.explanation} Exercise: ${lesson.exercise}`;

    const meta = document.createElement("div");
    meta.className = "res-meta";
    meta.textContent = `Expected: ${lesson.expected} | Hint: ${lesson.hint}`;

    const actions = document.createElement("div");
    actions.className = "res-actions";

    const loadBtn = document.createElement("button");
    loadBtn.type = "button";
    loadBtn.className = "btn btn-secondary btn-sm";
    loadBtn.textContent = "Load lesson";
    loadBtn.addEventListener("click", () => loadCodeIntoEditor(lesson));

    const doneBtn = document.createElement("button");
    doneBtn.type = "button";
    doneBtn.className = "btn btn-ghost btn-sm";
    doneBtn.textContent = isDone ? "Mark incomplete" : "Mark complete";
    doneBtn.addEventListener("click", () => {
      if (completedLessons.has(lesson.id)) completedLessons.delete(lesson.id);
      else completedLessons.add(lesson.id);
      saveProgress();
      renderLessons();
    });

    actions.append(loadBtn, doneBtn);
    card.append(title, desc, meta, actions);
    frag.appendChild(card);
  }
  els.panelLearn.replaceChildren(frag);
}

function renderGallery() {
  const byCategory = new Map();
  for (const ex of EXAMPLES) {
    if (!byCategory.has(ex.category)) byCategory.set(ex.category, []);
    byCategory.get(ex.category).push(ex);
  }
  const frag = document.createDocumentFragment();
  for (const [cat, items] of byCategory) {
    const h = document.createElement("div");
    h.className = "cat-heading";
    h.textContent = cat;
    frag.appendChild(h);

    for (const ex of items) {
      const card = document.createElement("article");
      card.className = "res-item";

      const title = document.createElement("h3");
      title.className = "res-title";
      title.textContent = ex.title;

      const meta = document.createElement("div");
      meta.className = "res-meta";
      meta.textContent = ex.difficulty;

      const desc = document.createElement("p");
      desc.className = "res-desc";
      desc.textContent = `${ex.description} ${ex.expected}`;

      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "btn btn-secondary btn-sm";
      btn.textContent = "Load example";
      btn.addEventListener("click", () => {
        els.exampleSelect.value = ex.id;
        loadCodeIntoEditor(ex);
      });

      card.append(title, meta, desc, btn);
      frag.appendChild(card);
    }
  }
  els.panelGallery.replaceChildren(frag);
}

function renderAiPanel() {
  const frag = document.createDocumentFragment();

  const intro = document.createElement("article");
  intro.className = "res-item";
  const h = document.createElement("h3");
  h.className = "res-title";
  h.textContent = "Prompt for AI assistants";
  const p = document.createElement("p");
  p.className = "res-desc";
  p.textContent = AI_INTRO;

  const pre = document.createElement("pre");
  pre.className = "res-code";
  pre.textContent = AI_PROMPT_TEMPLATE;

  const copyBtn = document.createElement("button");
  copyBtn.type = "button";
  copyBtn.className = "btn btn-primary btn-sm";
  copyBtn.textContent = "Copy prompt";
  copyBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(AI_PROMPT_TEMPLATE);
      copyBtn.textContent = "Copied!";
      setTimeout(() => { copyBtn.textContent = "Copy prompt"; }, 1400);
    } catch {
      copyBtn.textContent = "Select & copy manually";
    }
  });
  intro.append(h, p, pre, copyBtn);

  const tips = document.createElement("article");
  tips.className = "res-item";
  const th = document.createElement("h3");
  th.className = "res-title";
  th.textContent = "Common AI mistakes to check";
  const ul = document.createElement("ul");
  ul.className = "res-desc";
  for (const tip of AI_TIPS) {
    const li = document.createElement("li");
    li.textContent = tip;
    ul.appendChild(li);
  }
  tips.append(th, ul);

  frag.append(intro, tips);
  els.panelAi.replaceChildren(frag);
}

function findNext() {
  const query = els.findInput.value;
  const text = els.codeEditor.value;
  if (!query) {
    els.findStatus.textContent = "";
    return;
  }
  const lowerText = text.toLowerCase();
  const lowerQuery = query.toLowerCase();
  let start = findIndex + 1;
  let idx = lowerText.indexOf(lowerQuery, start);
  if (idx === -1) idx = lowerText.indexOf(lowerQuery, 0);
  if (idx === -1) {
    els.findStatus.textContent = "Not found";
    findIndex = -1;
    return;
  }
  findIndex = idx;
  els.codeEditor.focus();
  els.codeEditor.setSelectionRange(idx, idx + query.length);
  els.findStatus.textContent = `Line ${text.slice(0, idx).split("\n").length}`;
  renderEditor();
}

function handleEditorKeydown(event) {
  const ta = els.codeEditor;
  if (event.key === "Tab") {
    event.preventDefault();
    const start = ta.selectionStart;
    const end = ta.selectionEnd;
    if (event.shiftKey) {
      const lineStart = ta.value.lastIndexOf("\n", start - 1) + 1;
      const chunk = ta.value.slice(lineStart, lineStart + 4);
      const strip = chunk.match(/^ {1,4}/);
      if (strip) {
        ta.value = ta.value.slice(0, lineStart) + ta.value.slice(lineStart + strip[0].length);
        ta.setSelectionRange(Math.max(lineStart, start - strip[0].length), Math.max(lineStart, end - strip[0].length));
      }
    } else {
      ta.value = ta.value.slice(0, start) + "    " + ta.value.slice(end);
      ta.setSelectionRange(start + 4, start + 4);
    }
    markDirtyAndRender();
    return;
  }

  if (event.key === "Enter") {
    const start = ta.selectionStart;
    const lineStart = ta.value.lastIndexOf("\n", start - 1) + 1;
    const currentLine = ta.value.slice(lineStart, start);
    const indentMatch = currentLine.match(/^\s*/);
    let indent = indentMatch ? indentMatch[0] : "";
    if (shouldIndentLine(currentLine)) {
      indent += "    ";
    }
    event.preventDefault();
    const end = ta.selectionEnd;
    ta.value = ta.value.slice(0, start) + "\n" + indent + ta.value.slice(end);
    ta.setSelectionRange(start + 1 + indent.length, start + 1 + indent.length);
    markDirtyAndRender();
  }
}

function markDirtyAndRender() {
  dirty = true;
  if (els.autosaveToggle.checked) {
    localStorage.setItem(STORAGE_KEYS.draft, els.codeEditor.value);
  }
  renderEditor();
}

function wireEvents() {
  els.checkBtn.addEventListener("click", () => runAction("check"));
  els.runBtn.addEventListener("click", () => runAction("run"));
  els.stopBtn.addEventListener("click", stopExecution);

  els.exampleSelect.addEventListener("change", () => {
    const found = EXAMPLES.find((e) => e.id === els.exampleSelect.value);
    if (found) loadCodeIntoEditor(found);
    else els.exampleSelect.value = currentExample.id;
  });

  els.themeBtn.addEventListener("click", () => {
    const next = document.documentElement.dataset.theme === "dark" ? "light" : "dark";
    document.documentElement.dataset.theme = next;
    localStorage.setItem(STORAGE_KEYS.theme, next);
  });

  els.settingsBtn.addEventListener("click", () => {
    const nextHidden = !els.settingsPanel.hidden;
    els.settingsPanel.hidden = nextHidden;
    els.settingsBtn.setAttribute("aria-expanded", String(!nextHidden));
  });

  els.fontSizeRange.addEventListener("input", () => applyFontSize(Number(els.fontSizeRange.value)));
  els.autosaveToggle.addEventListener("change", () => {
    localStorage.setItem(STORAGE_KEYS.autosave, String(els.autosaveToggle.checked));
    if (els.autosaveToggle.checked) localStorage.setItem(STORAGE_KEYS.draft, els.codeEditor.value);
  });
  els.clearDraftBtn.addEventListener("click", () => {
    localStorage.removeItem(STORAGE_KEYS.draft);
    appendTerm("term-status", "Saved draft deleted from this browser.");
  });
  els.clearProgressBtn.addEventListener("click", () => {
    completedLessons.clear();
    saveProgress();
    renderLessons();
    appendTerm("term-status", "Lesson progress cleared.");
  });

  els.findBtn.addEventListener("click", () => {
    const open = els.findBar.hidden;
    els.findBar.hidden = !open;
    els.findBtn.setAttribute("aria-expanded", String(open));
    if (open) els.findInput.focus();
  });
  els.findCloseBtn.addEventListener("click", () => {
    els.findBar.hidden = true;
    els.findBtn.setAttribute("aria-expanded", "false");
  });
  els.findNextBtn.addEventListener("click", findNext);
  els.findInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      findNext();
    }
  });

  els.copyCodeBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(els.codeEditor.value);
      appendTerm("term-status", "Code copied to clipboard.");
    } catch {
      appendTerm("term-status", "Could not copy automatically. Select code and press Ctrl+C.");
    }
  });

  els.downloadBtn.addEventListener("click", () => {
    const blob = new Blob([els.codeEditor.value], { type: "text/plain;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${currentExample.id || "program"}.vilok`;
    document.body.appendChild(a);
    a.click();
    a.remove();
    URL.revokeObjectURL(url);
  });

  els.resetExampleBtn.addEventListener("click", () => loadCodeIntoEditor(currentExample));
  els.clearEditorBtn.addEventListener("click", () => {
    if (!maybeConfirmReplace()) return;
    els.codeEditor.value = "";
    errorLine = null;
    dirty = false;
    renderEditor();
  });

  els.copyOutputBtn.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(outputHistory.join("\n"));
      appendTerm("term-status", "Output copied to clipboard.");
    } catch {
      appendTerm("term-status", "Could not copy output automatically.");
    }
  });
  els.clearOutputBtn.addEventListener("click", clearOutput);

  els.codeEditor.addEventListener("input", markDirtyAndRender);
  els.codeEditor.addEventListener("scroll", syncScroll);
  els.codeEditor.addEventListener("click", renderEditor);
  els.codeEditor.addEventListener("keyup", renderEditor);
  els.codeEditor.addEventListener("keydown", handleEditorKeydown);

  document.querySelectorAll(".tab-btn").forEach((btn) => {
    btn.addEventListener("click", () => switchMobilePane(btn.dataset.mobilePane));
  });

  const resourceTabs = [
    { tab: "tabLearn", panel: "panelLearn" },
    { tab: "tabGallery", panel: "panelGallery" },
    { tab: "tabAi", panel: "panelAi" }
  ];
  for (const item of resourceTabs) {
    document.getElementById(item.tab).addEventListener("click", () => {
      for (const other of resourceTabs) {
        const active = other.tab === item.tab;
        const tabEl = document.getElementById(other.tab);
        const panelEl = document.getElementById(other.panel);
        tabEl.classList.toggle("active", active);
        tabEl.setAttribute("aria-selected", String(active));
        panelEl.hidden = !active;
      }
    });
  }

  document.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
      event.preventDefault();
      runAction("run");
    } else if (event.key === "F8") {
      event.preventDefault();
      runAction("check");
    } else if (event.key === "Escape" && isRunning) {
      event.preventDefault();
      stopExecution();
    }
  });
}

async function init() {
  loadStorage();
  try {
    wasm = await loadWasm();
    wasm.vilok_playground_json();
    const data = JSON.parse(readResult(wasm));
    EXAMPLES = data.examples;
    LESSONS = data.lessons;
    AI_PROMPT_TEMPLATE = data.aiPrompt;
    AI_INTRO = data.aiIntro;
    AI_TIPS = data.aiTips;
    currentExample = EXAMPLES[0];
  } catch (err) {
    setEngineStatus("WASM failed to load", true);
    appendTerm("term-error", `Could not load the Rust/WASM module: ${err instanceof Error ? err.message : String(err)}`);
    return;
  }

  populateSelect();
  renderLessons();
  renderGallery();
  renderAiPanel();
  wireEvents();

  const params = new URLSearchParams(window.location.search);
  const reqExampleId = params.get("example");
  const reqLessonId = Number(params.get("lesson"));
  const requestedExample = reqExampleId ? EXAMPLES.find((e) => e.id === reqExampleId) : null;
  const requestedLesson = Number.isInteger(reqLessonId) ? LESSONS.find((l) => l.id === reqLessonId) : null;

  if (requestedExample) {
    els.exampleSelect.value = requestedExample.id;
    loadCodeIntoEditor(requestedExample, true);
  } else if (requestedLesson) {
    loadCodeIntoEditor(requestedLesson, true);
  } else {
    const savedDraft = els.autosaveToggle.checked ? localStorage.getItem(STORAGE_KEYS.draft) : null;
    if (savedDraft) {
      els.codeEditor.value = savedDraft;
      els.inputLines.value = EXAMPLES[0].defaultInput;
      renderEditor();
      appendTerm("term-status", "Restored your saved draft. Click Run to execute.");
    } else {
      loadCodeIntoEditor(EXAMPLES[0], true);
    }
  }

  spawnWorker();
}

init();

// MeshForge Studio — UI Maker Undo/Redo, Alignment, Chrome Editor & Hotkeys

const uiMakerHistory = { undo: [], redo: [] };
const uiDslBlobCache = new Map();

function pushUiHistory() {
  if (!uiMakerState.spec) return;
  const snap = JSON.stringify(uiMakerState.spec);
  if (uiMakerHistory.undo[uiMakerHistory.undo.length - 1] === snap) return;
  uiMakerHistory.undo.push(snap);
  if (uiMakerHistory.undo.length > 50) uiMakerHistory.undo.shift();
  uiMakerHistory.redo.length = 0;
}

function uiMakerUndo() {
  if (uiMakerHistory.undo.length < 2) return;
  const cur = uiMakerHistory.undo.pop();
  uiMakerHistory.redo.push(cur);
  uiMakerState.spec = JSON.parse(uiMakerHistory.undo[uiMakerHistory.undo.length - 1]);
  renderUiMakerAll(false);
}

function uiMakerRedo() {
  if (!uiMakerHistory.redo.length) return;
  const next = uiMakerHistory.redo.pop();
  uiMakerHistory.undo.push(next);
  uiMakerState.spec = JSON.parse(next);
  renderUiMakerAll(false);
}

function moveUiLayerZ(delta) {
  const s = uiMakerState.spec;
  if (!s?.layers?.length || uiMakerState.selKind !== "layer") return;
  const i = uiMakerState.selectedIdx;
  const j = i + delta;
  if (j < 0 || j >= s.layers.length) return;
  const [item] = s.layers.splice(i, 1);
  s.layers.splice(j, 0, item);
  uiMakerState.selectedIdx = j;
  renderUiMakerAll();
}

function alignSelectedLayer(mode) {
  const s = uiMakerState.spec;
  if (!s?.layers?.length || uiMakerState.selKind !== "layer") return;
  const l = s.layers[uiMakerState.selectedIdx];
  if (!l) return;
  const d = computeArtboardDims(s);
  const pad = d.pad;
  if (mode === "left") l.x = pad;
  else if (mode === "cx") l.x = Math.round((d.totalW - l.w) / 2);
  else if (mode === "right") l.x = d.totalW - pad - l.w;
  else if (mode === "top") l.y = pad;
  else if (mode === "cy") l.y = Math.round((d.totalH - l.h) / 2);
  else if (mode === "bottom") l.y = d.totalH - pad - l.h;
  renderUiMakerAll();
}

function autoLayoutLayers(axis) {
  const s = uiMakerState.spec;
  if (!s?.layers?.length) return;
  const vis = s.layers.filter((l) => l.visible !== false);
  if (vis.length < 2) return;
  const gap = 12;
  let cur = axis === "h" ? vis[0].x : vis[0].y;
  const anchor = axis === "h" ? vis[0].y : vis[0].x;
  for (const l of vis) {
    if (axis === "h") { l.x = cur; l.y = anchor; cur += l.w + gap; }
    else { l.y = cur; l.x = anchor; cur += l.h + gap; }
  }
  renderUiMakerAll();
}

function requestDslIconBlob(dsl, imgEl) {
  const key = dsl.trim();
  if (!key) return;
  if (uiDslBlobCache.has(key)) {
    imgEl.src = uiDslBlobCache.get(key);
    return;
  }
  fetch("/api/icon.png?res=224", { method: "POST", body: key })
    .then((r) => (r.ok ? r.blob() : null))
    .then((b) => {
      if (!b) return;
      if (uiDslBlobCache.size >= 48) {
        const first = uiDslBlobCache.keys().next().value;
        URL.revokeObjectURL(uiDslBlobCache.get(first));
        uiDslBlobCache.delete(first);
      }
      const u = URL.createObjectURL(b);
      uiDslBlobCache.set(key, u);
      imgEl.src = u;
    })
    .catch(() => {});
}

function renderUiChromeInspector() {
  const box = $("uiChromeInsp");
  const s = uiMakerState.spec;
  if (!box || !s) return;
  const show = uiMakerState.selKind === "chrome";
  box.classList.toggle("hidden", !show);
  if (!show) return;

  let html = `<div class="ui-section-hdr"><span>Chrome Blocks Editor</span></div>`;
  if (s.header) {
    const pillsTxt = (s.header.pills || []).map(([lbl, col]) => `${lbl}|${col}`).join(", ");
    html += `
      <div class="muted" style="font-size:10px;margin-top:6px;">Header</div>
      <div class="prop-grid">
        <label>Title</label><input id="uiHdrTitle" type="text" value="${escHtml(s.header.title)}" />
        <label>Sub</label><input id="uiHdrSub" type="text" value="${escHtml(s.header.subtitle || "")}" />
        <label>Pills</label><input id="uiHdrPills" type="text" value="${escHtml(pillsTxt)}" title="Label|#hex, Label2|#hex" />
      </div>`;
  }
  if (s.tab_bar) {
    html += `
      <div class="muted" style="font-size:10px;margin-top:6px;">Tab Bar</div>
      <div class="prop-grid">
        <label>Tabs</label><input id="uiTabsCsv" type="text" value="${escHtml((s.tab_bar.tabs || []).join(", "))}" />
        <label>Active</label><input id="uiTabAct" type="number" min="0" max="${Math.max(0, (s.tab_bar.tabs?.length || 1) - 1)}" value="${s.tab_bar.active || 0}" />
      </div>`;
  }
  if (s.footer) {
    const stTxt = (s.footer.stats || []).map(([l, v, c]) => `${l}:${Math.round((v || 0) * 100)}:${c}`).join(", ");
    html += `
      <div class="muted" style="font-size:10px;margin-top:6px;">Footer</div>
      <div class="prop-grid">
        <label>Stats</label><input id="uiFootStats" type="text" value="${escHtml(stTxt)}" title="DMG:85:#ef4444, RATE:72:#ffd43b" />
        <label>CTA</label><input id="uiFootCta" type="text" value="${escHtml(s.footer.cta_label || "")}" />
        <label>CTA Col</label><input id="uiFootCtaCol" type="color" value="${safeCssColor(s.footer.cta_color || "#22c55e")}" />
        <label>Sec</label><input id="uiFootSec" type="text" value="${escHtml(s.footer.sec_label || "")}" />
        <label>Sec Col</label><input id="uiFootSecCol" type="color" value="${safeCssColor(s.footer.sec_color || "#f59e0b")}" />
      </div>`;
  }
  if (!s.header && !s.tab_bar && !s.footer) {
    html += `<div class="muted" style="font-size:11px;margin-top:6px;">Enable Header, Tabs or Footer in the left pane to edit them here.</div>`;
  }
  box.innerHTML = html;

  const bind = (id, fn) => { const el = $(id); if (el) el.onchange = () => { fn(el.value); renderUiMakerAll(); }; };
  if (s.header) {
    bind("uiHdrTitle", (v) => { s.header.title = v; });
    bind("uiHdrSub", (v) => { s.header.subtitle = v; });
    bind("uiHdrPills", (v) => {
      s.header.pills = v.split(",").map((p) => p.trim()).filter(Boolean).map((p) => {
        const [lbl, col] = p.split("|");
        return [(lbl || "").trim(), (col || "#ffd43b").trim()];
      });
    });
  }
  if (s.tab_bar) {
    bind("uiTabsCsv", (v) => { s.tab_bar.tabs = v.split(",").map((x) => x.trim()).filter(Boolean); });
    bind("uiTabAct", (v) => { s.tab_bar.active = Math.max(0, Number(v) || 0); });
  }
  if (s.footer) {
    bind("uiFootStats", (v) => {
      s.footer.stats = v.split(",").map((p) => p.trim()).filter(Boolean).map((p) => {
        const [l, pct, c] = p.split(":");
        return [(l || "STAT").trim(), Math.max(0, Math.min(1, (Number(pct) || 50) / 100)), (c || "#38bdf8").trim()];
      });
    });
    bind("uiFootCta", (v) => { s.footer.cta_label = v; });
    bind("uiFootCtaCol", (v) => { s.footer.cta_color = v; });
    bind("uiFootSec", (v) => { s.footer.sec_label = v; });
    bind("uiFootSecCol", (v) => { s.footer.sec_color = v; });
  }
}

window.addEventListener("keydown", (e) => {
  const modal = $("uiMakerModal");
  if (!modal || modal.classList.contains("hidden")) return;
  if (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA" || e.target.tagName === "SELECT") return;
  const k = e.key.toLowerCase();
  if (e.ctrlKey && k === "z") { e.preventDefault(); uiMakerUndo(); return; }
  if (e.ctrlKey && k === "y") { e.preventDefault(); uiMakerRedo(); return; }
  if (e.key === "Escape") { modal.classList.add("hidden"); return; }
  if (e.key === "Delete" || e.key === "Backspace") {
    e.preventDefault();
    if (uiMakerState.selKind === "layer") $("btnUiDelLayer")?.click();
    else if (uiMakerState.selKind === "card") $("btnUiDelCard")?.click();
    return;
  }
  if (uiMakerState.selKind === "layer" && ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.key)) {
    const l = uiMakerState.spec?.layers?.[uiMakerState.selectedIdx];
    if (!l) return;
    e.preventDefault();
    const step = e.shiftKey ? 8 : 1;
    if (e.key === "ArrowLeft") l.x -= step;
    if (e.key === "ArrowRight") l.x += step;
    if (e.key === "ArrowUp") l.y -= step;
    if (e.key === "ArrowDown") l.y += step;
    renderUiMakerAll();
  }
});

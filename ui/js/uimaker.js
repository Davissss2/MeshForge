// MeshForge Studio — Figma-Style UI Maker Workspace, Inspector, Themes & Export

const uiMakerState = {
  spec: null,
  selKind: "card", // "card" | "layer"
  selectedIdx: 0,
  templates: [],
  themes: [],
  presets: [],
  zoom: "fit",
  snapGrid: true,
  refUrl: null,
  refOpacity: 0,
  refBlend: "normal",
  sheetBlobUrl: null,
  mounted: false,
};

const RARITY_SWATCHES = [
  ["Default", ""],
  ["Rare", "#38bdf8"],
  ["Epic", "#d946ef"],
  ["Legend", "#f59e0b"],
  ["Mythic", "#22f2ff"],
  ["Crimson", "#f43f5e"],
  ["Emerald", "#22ff88"],
];

function mountUiMakerDom() {
  const modal = $("uiMakerModal");
  if (!modal || uiMakerState.mounted) return;
  uiMakerState.mounted = true;
  modal.innerHTML = `
    <div class="studio-modal-card uimaker-card">
      <div class="studio-modal-head">
        <h3>MeshForge UI Studio — Figma-Style Game UI &amp; 3D Icon Composer</h3>
        <div class="toolbar-group">
          <select id="uiTplSelect" title="UI Template" style="max-width:155px;"></select>
          <select id="uiFmtSelect" title="Reflow Aspect Format" style="max-width:135px;"><option value="">Format...</option></select>
          <button class="btn-mini btn-soft" id="btnUiDslRun" title="Execute compact UI Micro-DSL (auto-layout)">UI DSL</button>
          <button class="btn-mini btn-soft" id="btnUiAudit" title="Audit layout, overflow, contrast & overlaps">Audit</button>
          <button class="btn-mini btn-accent" id="btnUiSaveToProject" title="Guardar esta pantalla UI dentro de tu proyecto activo">Guardar en Proyecto</button>
          <button class="btn-mini btn-soft" id="btnUiImpJson">Load JSON</button>
          <button class="btn-mini btn-soft" id="btnUiExpJson">Save JSON</button>
          <button class="btn-mini btn-accent" id="btnUiRenderPng">Render PNG</button>
          <button class="btn-mini btn-soft" id="btnUiExportSvg" title="Export editable vector SVG (Figma/Illustrator)">SVG</button>
          <button class="btn-mini btn-soft" id="btnUiExportHtml" title="Export responsive standalone HTML+CSS">HTML</button>
          <button class="btn-mini btn-soft" id="btnUiAnimGif" title="Render Animated GIF Preview">Anim GIF</button>
          <button class="btn-mini btn-accent" id="btnUiCopyRoblox" title="Transform ANY UI into nested responsive animated Roblox Luau + Live Sync">Transform -> Roblox</button>
          <button class="btn-mini btn-soft" id="btnUiRobloxRbxmx" title="Download drag-and-drop nested animated Roblox .rbxmx">Roblox .rbxmx</button>
          <button class="btn-mini btn-soft" id="btnUiRobloxPlugin" title="Download Roblox Studio Live Auto-Sync Plugin">Roblox Plugin</button>
          <button class="btn-mini btn-soft" id="btnUiExportZip">Export Pack (.zip)</button>
          <button class="btn-mini" id="btnCloseUiMaker">Close</button>
        </div>
      </div>
      <div class="ui-toolbar">
        <span class="muted" style="font-size:11px;">Add:</span>
        <button class="btn-mini btn-soft" id="btnUiAddCard">+ Card</button>
        <button class="btn-mini btn-soft" id="btnUiAddCurrent">+ Live 3D</button>
        <button class="btn-mini" id="btnUiAddPanel">+ Panel</button>
        <button class="btn-mini" id="btnUiAddBtn">+ Button</button>
        <button class="btn-mini" id="btnUiAddBar">+ Stat Bar</button>
        <button class="btn-mini" id="btnUiAddRadial">+ Radial</button>
        <button class="btn-mini" id="btnUiAddBadge">+ Badge</button>
        <button class="btn-mini" id="btnUiAddText">+ Text</button>
        <button class="btn-mini" id="btnUiAddIcon3d">+ 3D Icon</button>
        <button class="btn-mini" id="btnUiAddSlot">+ Slot</button>
        <button class="btn-mini" id="btnUiAddInput">+ Input</button>
        <button class="btn-mini" id="btnUiAddToggle">+ Toggle</button>
        <button class="btn-mini" id="btnUiAddImg" title="Add Custom PNG Image/Logo">+ Image</button>
        <input id="uiImgFile" type="file" accept="image/png" class="hidden" />
        <div class="sep"></div>
        <button class="btn-mini" id="btnUiUndo" title="Undo (Ctrl+Z)">Undo</button>
        <button class="btn-mini" id="btnUiRedo" title="Redo (Ctrl+Y)">Redo</button>
        <div class="sep"></div>
        <span class="muted" style="font-size:11px;">Theme:</span>
        <div id="uiThemeSwatches" class="ui-swatch-row"></div>
        <div class="sep"></div>
        <button class="btn-mini" id="btnUiRefPick" title="Overlay a reference screenshot for 1:1 recreation">Ref Overlay</button>
        <input id="uiRefFile" type="file" accept="image/*" class="hidden" />
        <input id="uiRefOp" type="range" min="0" max="100" value="0" style="width:74px;" title="Reference Opacity" />
        <select id="uiRefBlend" style="width:76px;font-size:11px;">
          <option value="normal">Overlay</option>
          <option value="difference">Diff 1:1</option>
        </select>
        <div class="sep"></div>
        <select id="uiZoomSel" style="width:70px;font-size:11px;">
          <option value="fit">Fit</option><option value="0.6">60%</option><option value="0.75">75%</option><option value="1">100%</option>
        </select>
        <label style="font-size:11px;display:flex;align-items:center;gap:4px;"><input id="uiSnapChk" type="checkbox" checked /> Snap 8px</label>
        <input id="uiJsonFile" type="file" accept=".json" class="hidden" />
      </div>
      <div class="studio-modal-body">
        <div class="uimaker-workspace">
          <div class="ui-left-pane">
            <div class="ui-section-hdr"><span>Chrome Blocks</span><button class="btn-mini" id="btnUiEditChrome">Edit</button></div>
            <div class="toolbar-group" style="flex-wrap:wrap;gap:4px;">
              <button class="btn-mini" id="btnUiToggleHdr">Header</button>
              <button class="btn-mini" id="btnUiToggleTabs">Tabs</button>
              <button class="btn-mini" id="btnUiToggleFoot">Footer</button>
            </div>
            <div class="ui-section-hdr"><span>Grid Cards (<span id="uiCardCnt">0</span>)</span></div>
            <div id="uiCardsList" class="ui-layer-list"></div>
            <div class="ui-section-hdr"><span>Free Layers (<span id="uiLayerCnt">0</span>)</span></div>
            <div id="uiLayersList" class="ui-layer-list"></div>
          </div>
          <div id="uiCenterStage" class="ui-center-stage">
            <div id="uiArtboardWrap" class="ui-artboard-wrap"><div id="uiArtboard" class="ui-artboard"></div></div>
            <div id="uiMakerStatus" class="muted" style="font-size:11px;">Drag free layers to position (8px snap), drag blue corner to resize, double-click any 3D card to open in Viewport.</div>
            <img id="uiSheetPreview" class="uimaker-sheet-preview hidden" alt="Rendered UI PNG" />
          </div>
          <div class="ui-right-pane">
            <div class="ui-section-hdr"><span>Canvas &amp; Frame</span></div>
            <div class="prop-grid">
              <label>Cols</label><input id="uiCols" type="number" min="1" max="12" value="6" />
              <label>Cell px</label><input id="uiCellSz" type="number" min="96" max="384" step="8" value="224" />
              <label>Canvas</label><div style="display:flex;gap:4px;"><input id="uiCanW" type="number" placeholder="Auto" style="width:62px;" /><input id="uiCanH" type="number" placeholder="Auto" style="width:62px;" /></div>
              <label>Gap</label><input id="uiGap" type="number" min="2" max="32" value="8" />
              <label>Cut px</label><input id="uiCutPx" type="number" min="0" max="48" value="28" />
              <label>Frame</label><input id="uiColFrame" type="color" value="#ffd43b" />
              <label>Top</label><input id="uiColTop" type="color" value="#167ad0" />
              <label>Bottom</label><input id="uiColBot" type="color" value="#084b96" />
              <label>Border</label><input id="uiColBorder" type="color" value="#4cc0ff" />
            </div>
            <div id="uiChromeInsp" class="hidden"></div>
            <div id="uiCardInsp">
              <div class="ui-section-hdr"><span>Selected Card</span></div>
              <div class="prop-grid" style="margin-top:6px;">
                <label>Badge</label><input id="uiCardBadge" type="text" />
                <label>Sub</label><input id="uiCardSub" type="text" placeholder="MYTHIC" />
                <label>Title</label><input id="uiCardTitle" type="text" />
                <label>3D Model</label><select id="uiCardPreset"></select>
                <label>Scale</label><input id="uiCardScale" type="number" step="0.05" min="0.4" max="1.4" value="1.0" />
                <label>Offset</label><div style="display:flex;gap:4px;"><input id="uiCardOx" type="number" step="0.05" min="-0.5" max="0.5" style="width:62px;" /><input id="uiCardOy" type="number" step="0.05" min="-0.5" max="0.5" style="width:62px;" /></div>
                <label>Yaw/Pit</label><div style="display:flex;gap:4px;"><input id="uiCardYaw" type="number" step="15" min="-180" max="180" style="width:62px;" /><input id="uiCardPit" type="number" step="10" min="-70" max="70" style="width:62px;" /></div>
              </div>
              <div class="muted" style="font-size:10px;margin:6px 0 3px;">Rarity Border</div>
              <div id="uiRarityRow" class="ui-swatch-row"></div>
              <div class="toolbar-group" style="margin-top:8px;flex-wrap:wrap;">
                <button class="btn-mini btn-accent" id="btnUiLoad3d">Open 3D</button>
                <button class="btn-mini" id="btnUiDupCard">Duplicate</button>
                <button class="btn-mini btn-danger" id="btnUiDelCard">Delete</button>
              </div>
            </div>
            <div id="uiLayerInsp" class="hidden">
              <div class="ui-section-hdr"><span>Selected Free Layer</span></div>
              <div class="prop-grid" style="margin-top:6px;">
                <label>X / Y</label><div style="display:flex;gap:4px;"><input id="uiLayX" type="number" style="width:62px;" /><input id="uiLayY" type="number" style="width:62px;" /></div>
                <label>W / H</label><div style="display:flex;gap:4px;"><input id="uiLayW" type="number" style="width:62px;" /><input id="uiLayH" type="number" style="width:62px;" /></div>
                <label>Text</label><input id="uiLayText" type="text" />
                <label>3D Model</label><select id="uiLayPreset"></select>
                <label>Bar %</label><input id="uiLayVal" type="range" min="0" max="100" value="80" />
                <label>Font/Cut</label><div style="display:flex;gap:4px;"><input id="uiLayFont" type="number" min="1" max="5" value="3" style="width:42px;" /><input id="uiLayCut" type="number" min="0" max="48" value="16" style="width:42px;" title="Chamfer px" /><input id="uiLayRad" type="number" min="0" max="96" value="0" style="width:42px;" title="Border Radius px" /></div>
                <label>Top/Bot</label><div style="display:flex;gap:4px;"><input id="uiLayTop" type="color" value="#167ad0" /><input id="uiLayBot" type="color" value="#084b96" /></div>
                <label>Brd/Acc</label><div style="display:flex;gap:4px;"><input id="uiLayBrd" type="color" value="#4cc0ff" /><input id="uiLayAcc" type="color" value="#22d3ee" /></div>
                <label>Text Col</label><div style="display:flex;gap:6px;align-items:center;"><input id="uiLayFg" type="color" value="#ffffff" /><select id="uiLayStyle" style="width:62px;font-size:10px;"><option value="sans">Sans AA</option><option value="black">Black AA</option><option value="pixel">Pixel</option><option value="bold">Bold</option></select><label style="font-size:10px;"><input id="uiLayShad" type="checkbox" checked /> Sh</label></div>
                <label>Pat/Anim</label><div style="display:flex;gap:4px;"><select id="uiLayPat" style="width:66px;font-size:10px;"><option value="">Flat</option><option value="studs">Studs</option><option value="rainbow">Rainbow</option><option value="stripes">Stripes</option><option value="halftone">Halftone</option><option value="grid">Grid</option><option value="hex">Hex</option></select><select id="uiLayAnim" style="width:64px;font-size:10px;"><option value="">Static</option><option value="bob">Bob</option><option value="pulse">Pulse</option><option value="rainbow">Rainbow</option><option value="shine">Shine</option><option value="hover">Hover</option></select></div>
                <label>Stroke/Tag</label><div style="display:flex;gap:4px;"><input id="uiLayStroke" type="number" min="0" max="8" value="0" style="width:46px;" title="Border Stroke px" /><input id="uiLaySub" type="text" placeholder="Secret / God" style="width:84px;" /></div>
              </div>
              <div class="toolbar-group" style="margin-top:6px;flex-wrap:wrap;gap:3px;">
                <button class="btn-mini" data-align="left" title="Align Left">L</button>
                <button class="btn-mini" data-align="cx" title="Center X">CX</button>
                <button class="btn-mini" data-align="right" title="Align Right">R</button>
                <button class="btn-mini" data-align="top" title="Align Top">T</button>
                <button class="btn-mini" data-align="cy" title="Center Y">CY</button>
                <button class="btn-mini" data-align="bottom" title="Align Bottom">B</button>
                <button class="btn-mini" id="btnUiHBox" title="Auto-Layout HBox">HBox</button>
                <button class="btn-mini" id="btnUiVBox" title="Auto-Layout VBox">VBox</button>
                <button class="btn-mini" id="btnUiLayUp" title="Bring Forward">Z+</button>
                <button class="btn-mini" id="btnUiLayDn" title="Send Backward">Z-</button>
              </div>
              <div class="toolbar-group" style="margin-top:6px;flex-wrap:wrap;">
                <button class="btn-mini" id="btnUiDupLayer">Duplicate</button>
                <button class="btn-mini btn-danger" id="btnUiDelLayer">Delete</button>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  `;
  wireUiMakerEvents(modal);
}

function addFreeLayer(kind) {
  const s = uiMakerState.spec;
  if (!s) return;
  s.layers = s.layers || [];
  const n = s.layers.length + 1;
  const presets = {
    panel: { w: 260, h: 140, text: `PANEL ${n}`, bg_top: "#167ad0", bg_bot: "#084b96", border: "#4cc0ff", accent: "#55c8ff" },
    button: { w: 180, h: 52, text: "EQUIP", bg_top: "#22c55e", bg_bot: "#15803d", border: "#86efac", accent: "#14532d" },
    bar: { w: 280, h: 28, text: "POWER 80%", bg_top: "#0a101c", bg_bot: "#0a101c", border: "#38bdf8", accent: "#22d3ee" },
    radial: { w: 120, h: 120, text: "80%", bg_top: "#0a101c", bg_bot: "#0a101c", border: "#38bdf8", accent: "#22d3ee" },
    badge: { w: 150, h: 36, text: "MYTHIC", bg_top: "#0ea5e9", bg_bot: "#0369a1", border: "#7dd3fc", accent: "#38f2ff" },
    text: { w: 260, h: 36, text: "TITLE TEXT", bg_top: "", bg_bot: "", border: "", accent: "#080b12" },
    icon3d: { w: 180, h: 180, text: "", bg_top: "", bg_bot: "", border: "", accent: "", preset: "armory_263" },
    slot: { w: 112, h: 112, text: "1", bg_top: "#10253a", bg_bot: "#091321", border: "#f59e0b", accent: "#f59e0b", preset: "armory_263", extra: "x1" },
    input: { w: 260, h: 42, text: "", bg_top: "#0e1726", bg_bot: "#080e18", border: "#38bdf8", accent: "#38bdf8", icon: "search", extra: "Search items..." },
    toggle: { w: 200, h: 36, text: "Sound FX", bg_top: "#0e1726", bg_bot: "#080e18", border: "#4cc0ff", accent: "#22c55e" },
  }[kind] || {};
  s.layers.push({
    id: `${kind}_${n}`, kind, visible: true, x: 40 + n * 16, y: 40 + n * 16,
    w: presets.w || 180, h: presets.h || 48, text: presets.text || "",
    bg_top: presets.bg_top || "#167ad0", bg_bot: presets.bg_bot || "#084b96",
    border: presets.border || "#4cc0ff", fg: "#ffffff", accent: presets.accent || "#38bdf8",
    cut_px: 0, value: 0.8, font_scale: 3, preset: presets.preset || null, dsl: null, shadow: true, radius_px: 10, yaw: 0, pitch: 0,
    font_style: "sans", icon: presets.icon || "", extra: presets.extra || "", opacity: 1.0, blur_px: 0, shadow_blur: 0,
  });
  uiMakerState.selKind = "layer";
  uiMakerState.selectedIdx = s.layers.length - 1;
  renderUiMakerAll();
}

async function loadSelectedUi3dModel() {
  const s = uiMakerState.spec;
  if (!s) return;
  const item = uiMakerState.selKind === "layer" ? s.layers?.[uiMakerState.selectedIdx] : s.cards?.[uiMakerState.selectedIdx];
  if (!item) return;
  const dsl = item.dsl?.trim() ? item.dsl : (item.preset ? `preset ${item.preset}` : "");
  if (!dsl) return;
  $("uiMakerModal")?.classList.add("hidden");
  await execDsl(dsl);
  syncCameraFromScene();
}

function renderUiMakerSidebar() {
  const s = uiMakerState.spec;
  if (!s) return;
  $("uiCardCnt").textContent = String(s.cards.length);
  $("uiLayerCnt").textContent = String((s.layers || []).length);
  $("btnUiToggleHdr").classList.toggle("btn-accent", !!s.header);
  $("btnUiToggleTabs").classList.toggle("btn-accent", !!s.tab_bar);
  $("btnUiToggleFoot").classList.toggle("btn-accent", !!s.footer);

  const cl = $("uiCardsList");
  cl.innerHTML = "";
  s.cards.forEach((c, i) => {
    const row = document.createElement("div");
    row.className = "ui-layer-row" + (uiMakerState.selKind === "card" && uiMakerState.selectedIdx === i ? " active" : "");
    row.innerHTML = `<span class="ui-layer-kind">${escHtml(c.badge || i + 1)}</span><span class="ui-layer-name">${escHtml(c.title || c.preset || "Card")}</span>`;
    row.onclick = () => { uiMakerState.selKind = "card"; uiMakerState.selectedIdx = i; renderUiMakerAll(); };
    cl.appendChild(row);
  });

  const ll = $("uiLayersList");
  ll.innerHTML = "";
  (s.layers || []).forEach((l, i) => {
    const row = document.createElement("div");
    row.className = "ui-layer-row" + (uiMakerState.selKind === "layer" && uiMakerState.selectedIdx === i ? " active" : "");
    row.style.opacity = l.visible === false ? "0.45" : "1";
    row.innerHTML = `<span class="ui-layer-kind">${escHtml(l.kind)}</span><span class="ui-layer-name">${escHtml(l.id)}</span>`;
    const vis = document.createElement("button");
    vis.className = "icon-btn";
    vis.textContent = l.visible === false ? "-" : "O";
    vis.title = "Toggle Visibility";
    vis.onclick = (ev) => { ev.stopPropagation(); l.visible = l.visible === false; renderUiMakerAll(); };
    row.appendChild(vis);
    row.onclick = () => { uiMakerState.selKind = "layer"; uiMakerState.selectedIdx = i; renderUiMakerAll(false); };
    ll.appendChild(row);
  });
}

function syncUiMakerInspector() {
  const s = uiMakerState.spec;
  if (!s) return;
  $("uiCols").value = s.cols; $("uiCellSz").value = s.cell_w; $("uiGap").value = s.gap;
  $("uiCanW").value = s.canvas_w || ""; $("uiCanH").value = s.canvas_h || "";
  $("uiCutPx").value = s.theme.corner_cut_px;
  $("uiColFrame").value = safeCssColor(s.theme.outer_border_hi);
  $("uiColTop").value = safeCssColor(s.theme.card_bg_top);
  $("uiColBot").value = safeCssColor(s.theme.card_bg_bot);
  $("uiColBorder").value = safeCssColor(s.theme.card_border);

  const isChrome = uiMakerState.selKind === "chrome";
  const isLayer = uiMakerState.selKind === "layer" && s.layers?.[uiMakerState.selectedIdx];
  $("uiCardInsp").classList.toggle("hidden", !!isLayer || isChrome || !s.cards.length);
  $("uiLayerInsp").classList.toggle("hidden", !isLayer);
  if (typeof renderUiChromeInspector === "function") renderUiChromeInspector();
  if (isLayer) {
    const l = s.layers[uiMakerState.selectedIdx];
    $("uiLayX").value = l.x; $("uiLayY").value = l.y; $("uiLayW").value = l.w; $("uiLayH").value = l.h;
    $("uiLayText").value = l.text || ""; $("uiLayPreset").value = l.preset || "";
    $("uiLayVal").value = Math.round((l.value ?? 0.8) * 100); $("uiLayFont").value = l.font_scale || 3;
    $("uiLayCut").value = l.cut_px ?? 16; $("uiLayRad").value = l.radius_px ?? 0;
    $("uiLayTop").value = safeCssColor(l.bg_top || "#167ad0"); $("uiLayBot").value = safeCssColor(l.bg_bot || "#084b96");
    $("uiLayBrd").value = safeCssColor(l.border || "#4cc0ff"); $("uiLayAcc").value = safeCssColor(l.accent || "#22d3ee");
    $("uiLayFg").value = safeCssColor(l.fg || "#ffffff"); $("uiLayShad").checked = l.shadow !== false;
    if ($("uiLayStyle")) $("uiLayStyle").value = l.font_style || "pixel";
    if ($("uiLayPat")) $("uiLayPat").value = l.pattern || "";
    if ($("uiLayAnim")) $("uiLayAnim").value = l.anim || "";
    if ($("uiLayStroke")) $("uiLayStroke").value = l.stroke_px ?? 0;
    if ($("uiLaySub")) $("uiLaySub").value = l.sub_text || "";
  } else if (!isChrome && s.cards[uiMakerState.selectedIdx]) {
    const c = s.cards[uiMakerState.selectedIdx];
    $("uiCardBadge").value = c.badge || ""; $("uiCardSub").value = c.sub_badge || "";
    $("uiCardTitle").value = c.title || ""; $("uiCardPreset").value = c.preset || "";
    $("uiCardScale").value = c.scale ?? 1.0;
    $("uiCardOx").value = c.offset_x ?? 0; $("uiCardOy").value = c.offset_y ?? 0;
    $("uiCardYaw").value = c.yaw ?? 0; $("uiCardPit").value = c.pitch ?? 0;
  }
}

function renderUiMakerAll(recordHist = true) {
  if (recordHist && typeof pushUiHistory === "function") pushUiHistory();
  renderUiMakerSidebar();
  syncUiMakerInspector();
  renderUiMakerCanvas();
}

function wireUiMakerEvents(modal) {
  $("btnCloseUiMaker").onclick = () => modal.classList.add("hidden");
  $("uiTplSelect").onchange = async (e) => {
    const r = await fetch(`/api/ui/templates?name=${encodeURIComponent(e.target.value)}`);
    if (r.ok) {
      uiMakerState.spec = await r.json();
      uiMakerState.selKind = uiMakerState.spec.cards.length ? "card" : "layer";
      uiMakerState.selectedIdx = 0;
      renderUiMakerAll();
    }
  };
  $("btnUiAddCard").onclick = () => {
    const s = uiMakerState.spec; if (!s) return;
    s.cards.push({ badge: `#${s.cards.length + 1}`, title: "New Item", preset: "armory_263", dsl: null, rarity: null, scale: 1.0, offset_x: 0, offset_y: 0, sub_badge: null });
    uiMakerState.selKind = "card"; uiMakerState.selectedIdx = s.cards.length - 1; renderUiMakerAll();
  };
  $("btnUiAddCurrent").onclick = () => {
    const s = uiMakerState.spec; if (!s) return;
    s.cards.push({ badge: `#${s.cards.length + 1}`, title: "Live 3D Scene", preset: null, dsl: state.dsl || "preset robot", rarity: "#38bdf8", scale: 1.0, offset_x: 0, offset_y: 0, sub_badge: "LIVE" });
    uiMakerState.selKind = "card"; uiMakerState.selectedIdx = s.cards.length - 1; renderUiMakerAll();
  };
  $("btnUiAddPanel").onclick = () => addFreeLayer("panel");
  $("btnUiAddBtn").onclick = () => addFreeLayer("button");
  $("btnUiAddBar").onclick = () => addFreeLayer("bar");
  $("btnUiAddRadial").onclick = () => addFreeLayer("radial");
  $("btnUiAddBadge").onclick = () => addFreeLayer("badge");
  $("btnUiAddText").onclick = () => addFreeLayer("text");
  $("btnUiAddIcon3d").onclick = () => addFreeLayer("icon3d");
  $("btnUiAddImg").onclick = () => $("uiImgFile")?.click();
  $("uiImgFile").onchange = (e) => {
    const f = e.target.files?.[0]; if (!f) return;
    const rd = new FileReader();
    rd.onload = () => {
      const s = uiMakerState.spec; if (!s) return;
      s.layers = s.layers || [];
      s.layers.push({
        id: `img_${s.layers.length + 1}`, kind: "image", visible: true, x: 48, y: 48, w: 160, h: 160,
        text: "", bg_top: "", bg_bot: "", border: "", fg: "#ffffff", accent: "", cut_px: 0, value: 1,
        font_scale: 3, preset: null, dsl: null, shadow: true, radius_px: 0, yaw: 0, pitch: 0,
        image_b64: String(rd.result || ""), font_style: "pixel",
      });
      uiMakerState.selKind = "layer"; uiMakerState.selectedIdx = s.layers.length - 1;
      renderUiMakerAll();
    };
    rd.readAsDataURL(f);
    e.target.value = "";
  };
  $("btnUiHBox").onclick = () => autoLayoutLayers("h");
  $("btnUiVBox").onclick = () => autoLayoutLayers("v");
  $("btnUiUndo").onclick = () => uiMakerUndo();
  $("btnUiRedo").onclick = () => uiMakerRedo();
  $("btnUiEditChrome").onclick = () => { uiMakerState.selKind = "chrome"; renderUiMakerAll(false); };
  $("btnUiLayUp").onclick = () => moveUiLayerZ(1);
  $("btnUiLayDn").onclick = () => moveUiLayerZ(-1);
  modal.querySelectorAll("[data-align]").forEach((b) => { b.onclick = () => alignSelectedLayer(b.dataset.align); });

  $("btnUiToggleHdr").onclick = () => {
    const s = uiMakerState.spec; if (!s) return;
    s.header = s.header ? null : { title: "ARMORY", subtitle: "LVL 42", pills: [["12450 G", "#ffd43b"], ["380 GEM", "#38e8ff"]], bg_top: "#103262", bg_bot: "#081c3a" };
    renderUiMakerAll();
  };
  $("btnUiToggleTabs").onclick = () => {
    const s = uiMakerState.spec; if (!s) return;
    s.tab_bar = s.tab_bar ? null : { tabs: ["ALL", "PRIMARY", "SNIPER", "HEAVY", "MELEE"], active: 0 };
    renderUiMakerAll();
  };
  $("btnUiToggleFoot").onclick = () => {
    const s = uiMakerState.spec; if (!s) return;
    s.footer = s.footer ? null : { stats: [["DMG", 0.85, "#ef4444"], ["RATE", 0.72, "#ffd43b"]], cta_label: "EQUIP", cta_color: "#22c55e", sec_label: "UPGRADE", sec_color: "#f59e0b" };
    renderUiMakerAll();
  };

  $("btnUiRefPick").onclick = () => $("uiRefFile").click();
  $("uiRefFile").onchange = (e) => {
    const f = e.target.files?.[0]; if (!f) return;
    if (uiMakerState.refUrl) URL.revokeObjectURL(uiMakerState.refUrl);
    uiMakerState.refUrl = URL.createObjectURL(f);
    uiMakerState.refOpacity = 45;
    $("uiRefOp").value = "45";
    renderUiMakerCanvas();
  };
  $("uiRefOp").oninput = (e) => { uiMakerState.refOpacity = Number(e.target.value) || 0; renderUiMakerCanvas(); };
  $("uiRefBlend").onchange = (e) => { uiMakerState.refBlend = e.target.value; renderUiMakerCanvas(); };
  $("uiZoomSel").onchange = (e) => { uiMakerState.zoom = e.target.value; renderUiMakerCanvas(); };
  $("uiSnapChk").onchange = (e) => { uiMakerState.snapGrid = e.target.checked; };

  const bindFrame = () => {
    const s = uiMakerState.spec; if (!s) return;
    s.cols = Math.max(1, Math.min(12, Number($("uiCols").value) || 6));
    const sz = Math.max(96, Math.min(384, Number($("uiCellSz").value) || 224));
    s.cell_w = sz; s.cell_h = sz; s.gap = Math.max(2, Math.min(32, Number($("uiGap").value) || 8));
    s.canvas_w = Number($("uiCanW").value) > 0 ? Math.max(256, Math.min(3840, Number($("uiCanW").value))) : null;
    s.canvas_h = Number($("uiCanH").value) > 0 ? Math.max(256, Math.min(2160, Number($("uiCanH").value))) : null;
    s.theme.corner_cut_px = Math.max(0, Math.min(48, Number($("uiCutPx").value) || 0));
    s.theme.outer_border_hi = $("uiColFrame").value; s.theme.card_bg_top = $("uiColTop").value;
    s.theme.card_bg_bot = $("uiColBot").value; s.theme.card_border = $("uiColBorder").value;
    s.theme.card_corner_accent = $("uiColBorder").value;
    pushUiHistory(); renderUiMakerCanvas();
  };
  for (const id of ["uiCols", "uiCellSz", "uiCanW", "uiCanH", "uiGap", "uiCutPx", "uiColFrame", "uiColTop", "uiColBot", "uiColBorder"]) $(id).onchange = bindFrame;

  const bindCard = () => {
    const c = uiMakerState.spec?.cards?.[uiMakerState.selectedIdx]; if (!c) return;
    c.badge = $("uiCardBadge").value; c.sub_badge = $("uiCardSub").value || null;
    c.title = $("uiCardTitle").value; c.preset = $("uiCardPreset").value || null;
    if (c.preset) c.dsl = null;
    c.scale = Math.max(0.4, Math.min(1.4, Number($("uiCardScale").value) || 1.0));
    c.offset_x = Math.max(-0.5, Math.min(0.5, Number($("uiCardOx").value) || 0));
    c.offset_y = Math.max(-0.5, Math.min(0.5, Number($("uiCardOy").value) || 0));
    c.yaw = Math.max(-180, Math.min(180, Number($("uiCardYaw").value) || 0));
    c.pitch = Math.max(-70, Math.min(70, Number($("uiCardPit").value) || 0));
    pushUiHistory(); renderUiMakerSidebar(); renderUiMakerCanvas();
  };
  for (const id of ["uiCardBadge", "uiCardSub", "uiCardTitle", "uiCardPreset", "uiCardScale", "uiCardOx", "uiCardOy", "uiCardYaw", "uiCardPit"]) $(id).onchange = bindCard;

  const bindLayer = () => {
    const l = uiMakerState.spec?.layers?.[uiMakerState.selectedIdx]; if (!l) return;
    l.x = Number($("uiLayX").value) || 0; l.y = Number($("uiLayY").value) || 0;
    l.w = Math.max(20, Number($("uiLayW").value) || 100); l.h = Math.max(16, Number($("uiLayH").value) || 40);
    l.text = $("uiLayText").value; l.preset = $("uiLayPreset").value || null;
    l.value = (Number($("uiLayVal").value) || 0) / 100; l.font_scale = Math.max(1, Math.min(5, Number($("uiLayFont").value) || 3));
    l.cut_px = Math.max(0, Math.min(48, Number($("uiLayCut").value) || 0));
    l.radius_px = Math.max(0, Math.min(96, Number($("uiLayRad").value) || 0));
    l.bg_top = $("uiLayTop").value; l.bg_bot = $("uiLayBot").value; l.border = $("uiLayBrd").value; l.accent = $("uiLayAcc").value;
    l.fg = $("uiLayFg").value; l.shadow = $("uiLayShad").checked;
    l.font_style = $("uiLayStyle")?.value || "pixel";
    l.pattern = $("uiLayPat")?.value || "";
    l.anim = $("uiLayAnim")?.value || "";
    l.stroke_px = Math.max(0, Math.min(8, Number($("uiLayStroke")?.value) || 0));
    l.sub_text = $("uiLaySub")?.value || "";
    renderUiMakerCanvas();
  };
  for (const id of ["uiLayX", "uiLayY", "uiLayW", "uiLayH", "uiLayText", "uiLayPreset", "uiLayVal", "uiLayFont", "uiLayCut", "uiLayRad", "uiLayTop", "uiLayBot", "uiLayBrd", "uiLayAcc", "uiLayFg", "uiLayStyle", "uiLayPat", "uiLayAnim", "uiLayStroke", "uiLaySub", "uiLayShad"]) $(id).oninput = bindLayer;

  $("btnUiLoad3d").onclick = loadSelectedUi3dModel;
  $("btnUiDupCard").onclick = () => {
    const s = uiMakerState.spec; const c = s?.cards?.[uiMakerState.selectedIdx]; if (!c) return;
    s.cards.splice(uiMakerState.selectedIdx + 1, 0, JSON.parse(JSON.stringify(c)));
    uiMakerState.selectedIdx += 1; renderUiMakerAll();
  };
  $("btnUiDelCard").onclick = () => {
    const s = uiMakerState.spec; if (!s || !s.cards.length) return;
    s.cards.splice(uiMakerState.selectedIdx, 1);
    uiMakerState.selectedIdx = Math.max(0, uiMakerState.selectedIdx - 1); renderUiMakerAll();
  };
  $("btnUiDupLayer").onclick = () => {
    const s = uiMakerState.spec; const l = s?.layers?.[uiMakerState.selectedIdx]; if (!l) return;
    const cp = JSON.parse(JSON.stringify(l)); cp.id += "_copy"; cp.x += 16; cp.y += 16;
    s.layers.push(cp); uiMakerState.selectedIdx = s.layers.length - 1; renderUiMakerAll();
  };
  $("btnUiDelLayer").onclick = () => {
    const s = uiMakerState.spec; if (!s || !s.layers?.length) return;
    s.layers.splice(uiMakerState.selectedIdx, 1);
    uiMakerState.selectedIdx = Math.max(0, uiMakerState.selectedIdx - 1); renderUiMakerAll();
  };

  $("btnUiExpJson").onclick = () => {
    const blob = new Blob([JSON.stringify(uiMakerState.spec, null, 2)], { type: "application/json" });
    const a = document.createElement("a"); const u = URL.createObjectURL(blob);
    a.href = u; a.download = "meshforge_ui_spec.json"; a.click(); setTimeout(() => URL.revokeObjectURL(u), 3000);
  };
  $("btnUiImpJson").onclick = () => $("uiJsonFile").click();
  $("uiJsonFile").onchange = async (e) => {
    const f = e.target.files?.[0]; if (!f) return;
    try { uiMakerState.spec = JSON.parse(await f.text()); uiMakerState.selectedIdx = 0; renderUiMakerAll(); } catch (_) {}
  };

  $("btnUiRenderPng").onclick = async () => {
    const s = uiMakerState.spec; if (!s) return;
    $("uiMakerStatus").textContent = "Rendering HD UI PNG via Rust engine...";
    const t0 = performance.now();
    const res = await fetch("/api/ui/render.png", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const blob = await res.blob();
    if (uiMakerState.sheetBlobUrl) URL.revokeObjectURL(uiMakerState.sheetBlobUrl);
    uiMakerState.sheetBlobUrl = URL.createObjectURL(blob);
    const img = $("uiSheetPreview"); img.src = uiMakerState.sheetBlobUrl; img.classList.remove("hidden");
    $("uiMakerStatus").textContent = `Rendered in ${((performance.now() - t0) / 1000).toFixed(2)}s (${(blob.size / 1024).toFixed(1)} KB)`;
  };
  $("btnUiAnimGif").onclick = async () => {
    const s = uiMakerState.spec; if (!s) return;
    $("uiMakerStatus").textContent = "Rendering animated UI GIF89a...";
    const res = await fetch("/api/ui/preview.gif?frames=16&fps=12", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const blob = await res.blob();
    if (uiMakerState.sheetBlobUrl) URL.revokeObjectURL(uiMakerState.sheetBlobUrl);
    uiMakerState.sheetBlobUrl = URL.createObjectURL(blob);
    const img = $("uiSheetPreview"); img.src = uiMakerState.sheetBlobUrl; img.classList.remove("hidden");
    $("uiMakerStatus").textContent = `Animated UI GIF ready (${(blob.size / 1024).toFixed(1)} KB)`;
  };
  $("btnUiCopyRoblox").onclick = async () => {
    const s = uiMakerState.spec; if (!s) return;
    const [res, rStat] = await Promise.all([
      fetch("/api/ui/roblox.luau", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) }),
      fetch("/api/ui/roblox-analyze", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) }),
    ]);
    if (!res.ok) return;
    const code = await res.text();
    const st = rStat.ok ? await rStat.json() : null;
    const info = st ? `${st.total_nodes} nodes (${st.nested_nodes} nested, depth ${st.max_depth}, ${st.animated_nodes} anims)` : `${code.length} chars`;
    try { await navigator.clipboard.writeText(code); $("uiMakerStatus").textContent = `Transformed -> Roblox (${info})! Copied Luau & pushed to Live Auto-Sync Plugin.`; }
    catch (_) {
      const blob = new Blob([code], { type: "text/plain" }); const a = document.createElement("a"); const u = URL.createObjectURL(blob);
      a.href = u; a.download = "roblox_import.luau"; a.click(); setTimeout(() => URL.revokeObjectURL(u), 3000);
      $("uiMakerStatus").textContent = `Transformed -> Roblox (${info}) -> Downloaded roblox_import.luau`;
    }
  };
  $("btnUiRobloxRbxmx").onclick = async () => {
    const s = uiMakerState.spec; if (!s) return;
    const res = await fetch("/api/ui/roblox.rbxmx", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const blob = await res.blob(); const a = document.createElement("a"); const u = URL.createObjectURL(blob);
    a.href = u; a.download = "meshforge_ui.rbxmx"; a.click(); setTimeout(() => URL.revokeObjectURL(u), 4000);
    $("uiMakerStatus").textContent = `Downloaded nested animated meshforge_ui.rbxmx -> Drag & drop straight into Roblox Studio StarterGui!`;
  };
  $("btnUiRobloxPlugin").onclick = () => {
    const a = document.createElement("a"); a.href = "/api/ui/roblox-plugin.luau"; a.download = "MeshForgeUIImporter.luau"; a.click();
    $("uiMakerStatus").textContent = "Downloaded MeshForgeUIImporter.luau -> Drop into %LOCALAPPDATA%\\Roblox\\Plugins\\ for 1-click Live Sync!";
  };
  $("btnUiExportZip").onclick = async () => {
    const s = uiMakerState.spec; if (!s) return;
    $("uiMakerStatus").textContent = "Packaging UI Pack (.zip)...";
    const res = await fetch("/api/ui/export.zip", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const blob = await res.blob(); const a = document.createElement("a"); const u = URL.createObjectURL(blob);
    a.href = u; a.download = "meshforge_ui_pack.zip"; a.click(); setTimeout(() => URL.revokeObjectURL(u), 5000);
    $("uiMakerStatus").textContent = `Exported meshforge_ui_pack.zip (${(blob.size / 1024).toFixed(1)} KB)`;
  };
  $("btnUiAddSlot")?.addEventListener("click", () => { pushUiHistory(); addFreeLayer("slot"); });
  $("btnUiAddInput")?.addEventListener("click", () => { pushUiHistory(); addFreeLayer("input"); });
  $("btnUiAddToggle")?.addEventListener("click", () => { pushUiHistory(); addFreeLayer("toggle"); });
  $("uiFmtSelect")?.addEventListener("change", async (e) => {
    const fmt = e.target.value;
    if (!fmt || !uiMakerState.spec) return;
    pushUiHistory();
    await fetch("/api/ui/render.png", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(uiMakerState.spec) });
    const res = await fetch("/api/ui/dsl", { method: "POST", headers: { "Content-Type": "text/plain" }, body: `format ${fmt}` });
    if (res.ok) {
      const data = await res.json();
      if (data.spec) { uiMakerState.spec = data.spec; renderUiMakerAll(); $("uiMakerStatus").textContent = `Reflowed UI to format '${fmt}' (${data.canvas?.[0]}x${data.canvas?.[1]})`; }
    }
    e.target.value = "";
  });
  $("btnUiDslRun")?.addEventListener("click", async () => {
    const code = window.prompt("Enter UI Micro-DSL (e.g. 'format mobile_portrait' or 'hstack bar anchor=bc size=480,84 gap=8 { slot s1 preset=armory_263; btn go \"PLAY\" bg=#22c55e icon=play }'):", "");
    if (!code || !code.trim()) return;
    pushUiHistory();
    const res = await fetch("/api/ui/dsl", { method: "POST", headers: { "Content-Type": "text/plain" }, body: code });
    if (res.ok) {
      const data = await res.json();
      if (data.spec) { uiMakerState.spec = data.spec; renderUiMakerAll(); }
      $("uiMakerStatus").textContent = `UI DSL: ${data.commands} cmds -> ${data.layers} layers, audit issues: ${data.audit?.issue_count ?? 0}`;
    }
  });
  $("btnUiAudit")?.addEventListener("click", async () => {
    const s = uiMakerState.spec; if (!s) return;
    const res = await fetch("/api/ui/audit", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const a = await res.json();
    $("uiMakerStatus").textContent = a.ok
      ? `Audit OK (0 issues, ${a.canvas?.[0]}x${a.canvas?.[1]}, ${a.layer_count} layers)`
      : `Audit found ${a.issue_count} issue(s): ${(a.issues || []).slice(0, 3).map((x) => `${x.kind}:${x.id || x.a}`).join(", ")}`;
  });
  $("btnUiExportSvg")?.addEventListener("click", async () => {
    const s = uiMakerState.spec; if (!s) return;
    const res = await fetch("/api/ui/export.svg", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const blob = await res.blob(); const a = document.createElement("a"); const u = URL.createObjectURL(blob);
    a.href = u; a.download = "meshforge_ui.svg"; a.click(); setTimeout(() => URL.revokeObjectURL(u), 4000);
    $("uiMakerStatus").textContent = `Exported editable vector SVG (${(blob.size / 1024).toFixed(1)} KB)`;
  });
  $("btnUiExportHtml")?.addEventListener("click", async () => {
    const s = uiMakerState.spec; if (!s) return;
    const res = await fetch("/api/ui/export.html", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(s) });
    if (!res.ok) return;
    const blob = await res.blob(); const a = document.createElement("a"); const u = URL.createObjectURL(blob);
    a.href = u; a.download = "meshforge_ui.html"; a.click(); setTimeout(() => URL.revokeObjectURL(u), 4000);
    $("uiMakerStatus").textContent = `Exported responsive HTML+CSS (${(blob.size / 1024).toFixed(1)} KB)`;
  });

  const rRow = $("uiRarityRow");
  RARITY_SWATCHES.forEach(([label, col]) => {
    const b = document.createElement("button");
    b.className = "ui-swatch";
    b.title = label;
    b.style.background = col || "#4cc0ff";
    b.onclick = () => {
      const c = uiMakerState.spec?.cards?.[uiMakerState.selectedIdx];
      if (!c) return;
      c.rarity = col || null;
      renderUiMakerCanvas();
    };
    rRow.appendChild(b);
  });
}

async function openUiMaker() {
  mountUiMakerDom();
  $("uiMakerModal")?.classList.remove("hidden");
  if (!uiMakerState.spec) {
    const [rTpl, rPre] = await Promise.all([fetch("/api/ui/templates"), fetch("/api/presets")]);
    if (rPre.ok) {
      uiMakerState.presets = await rPre.json();
      const opts = `<option value="">(None / Custom DSL)</option>` + uiMakerState.presets.map((p) => `<option value="${escHtml(p.name)}">${escHtml(p.name)}</option>`).join("");
      $("uiCardPreset").innerHTML = opts;
      $("uiLayPreset").innerHTML = opts;
    }
    if (rTpl.ok) {
      const data = await rTpl.json();
      uiMakerState.templates = data.templates || [];
      uiMakerState.themes = data.themes || [];
      uiMakerState.spec = data.default;
      $("uiTplSelect").innerHTML = uiMakerState.templates.map((t) => `<option value="${escHtml(t.id)}">${escHtml(t.id)}</option>`).join("");
      if ($("uiFmtSelect") && Array.isArray(data.formats)) {
        $("uiFmtSelect").innerHTML = `<option value="">Format...</option>` + data.formats.map((f) => `<option value="${escHtml(f.id)}">${escHtml(f.label)}</option>`).join("");
      }
      const tRow = $("uiThemeSwatches");
      tRow.innerHTML = "";
      uiMakerState.themes.forEach((th) => {
        const b = document.createElement("button");
        b.className = "ui-swatch";
        b.title = th.name;
        b.style.background = `linear-gradient(135deg, ${safeCssColor(th.card_bg_top)} 50%, ${safeCssColor(th.outer_border_hi)} 50%)`;
        b.onclick = () => { uiMakerState.spec.theme = JSON.parse(JSON.stringify(th)); renderUiMakerAll(); };
        tRow.appendChild(b);
      });
    }
  }
  renderUiMakerAll();
}

$("btnOpenUiMaker")?.addEventListener("click", openUiMaker);

window.refreshActiveUiFromServer = async function () {
  const modal = $("uiMakerModal");
  if (!modal || modal.classList.contains("hidden")) return;
  const res = await fetch("/api/ui/active");
  if (!res.ok) return;
  uiMakerState.spec = await res.json();
  renderUiMakerAll();
  const st = $("uiMakerStatus");
  if (st) st.textContent = "Live-synced UI from AI / MCP!";
};

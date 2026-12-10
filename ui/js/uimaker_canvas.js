// MeshForge Studio — Figma-Style Interactive Artboard Renderer, Drag/Resize & Reference Onion-Skin

function computeArtboardDims(spec) {
  const cols = Math.max(1, Math.min(12, spec.cols || 6));
  const cw = Math.max(96, Math.min(512, spec.cell_w || 224));
  const ch = Math.max(96, Math.min(512, spec.cell_h || 224));
  const gap = Math.max(2, Math.min(32, spec.gap || 8));
  const pad = Math.max(6, Math.min(48, spec.padding || 14));
  const hdrH = spec.header ? 64 : 0;
  const tabH = spec.tab_bar ? 44 : 0;
  const footH = spec.footer ? 96 : 0;
  const rows = spec.cards.length ? Math.ceil(spec.cards.length / cols) : 0;
  const gridH = rows > 0 ? rows * ch + (rows - 1) * gap : 0;
  const autoW = pad * 2 + cols * cw + (cols - 1) * gap;
  let autoH = pad * 2 + gridH;
  if (hdrH) autoH += hdrH + gap;
  if (tabH) autoH += tabH + gap;
  if (footH) autoH += footH + gap;
  const totalW = spec.canvas_w || autoW;
  const totalH = spec.canvas_h || Math.max(256, autoH);
  return { cols, cw, ch, gap, pad, hdrH, tabH, footH, gridH, totalW, totalH };
}

function getIconUrl(preset, dsl, yaw = 0, pitch = 0) {
  const ang = (yaw || pitch) ? `&yaw=${Math.round(yaw || 0)}&pitch=${Math.round(pitch || 0)}` : "";
  if (dsl && dsl.trim()) {
    if (dsl.length < 900) return `/api/icon.png?dsl=${encodeURIComponent(dsl)}&res=224${ang}`;
    return "__POST_DSL__";
  }
  if (preset) return `/api/icon.png?preset=${encodeURIComponent(preset)}&res=224${ang}`;
  return "";
}

let uiSnapGuides = [];

function computeSmartSnap(spec, idx, nx, ny, w, h) {
  const d = computeArtboardDims(spec);
  const thr = 6;
  const guides = [];
  const xs = [d.totalW / 2, d.pad, d.totalW - d.pad];
  const ys = [d.totalH / 2, d.pad, d.totalH - d.pad];
  (spec.layers || []).forEach((o, oi) => {
    if (oi === idx || o.visible === false) return;
    xs.push(o.x, o.x + o.w / 2, o.x + o.w);
    ys.push(o.y, o.y + o.h / 2, o.y + o.h);
  });
  let sx = nx, sy = ny;
  for (const gx of xs) {
    if (Math.abs(nx - gx) <= thr) { sx = Math.round(gx); guides.push({ dir: "v", pos: gx }); break; }
    if (Math.abs(nx + w / 2 - gx) <= thr) { sx = Math.round(gx - w / 2); guides.push({ dir: "v", pos: gx }); break; }
    if (Math.abs(nx + w - gx) <= thr) { sx = Math.round(gx - w); guides.push({ dir: "v", pos: gx }); break; }
  }
  for (const gy of ys) {
    if (Math.abs(ny - gy) <= thr) { sy = Math.round(gy); guides.push({ dir: "h", pos: gy }); break; }
    if (Math.abs(ny + h / 2 - gy) <= thr) { sy = Math.round(gy - h / 2); guides.push({ dir: "h", pos: gy }); break; }
    if (Math.abs(ny + h - gy) <= thr) { sy = Math.round(gy - h); guides.push({ dir: "h", pos: gy }); break; }
  }
  return { x: sx, y: sy, guides };
}

function startLayerDrag(e, idx, mode, scale) {
  e.stopPropagation();
  e.preventDefault();
  const layer = uiMakerState.spec?.layers?.[idx];
  if (!layer) return;
  uiMakerState.selKind = "layer";
  uiMakerState.selectedIdx = idx;
  const startX = e.clientX;
  const startY = e.clientY;
  const orig = { x: layer.x, y: layer.y, w: layer.w, h: layer.h };
  const snap = (v) => (uiMakerState.snapGrid ? Math.round(v / 8) * 8 : Math.round(v));

  const onMove = (ev) => {
    const dx = (ev.clientX - startX) / scale;
    const dy = (ev.clientY - startY) / scale;
    if (mode === "move") {
      const rawX = snap(orig.x + dx), rawY = snap(orig.y + dy);
      const sn = computeSmartSnap(uiMakerState.spec, idx, rawX, rawY, layer.w, layer.h);
      layer.x = sn.x; layer.y = sn.y; uiSnapGuides = sn.guides;
    } else {
      layer.w = Math.max(24, snap(orig.w + dx));
      layer.h = Math.max(18, snap(orig.h + dy));
      uiSnapGuides = [];
    }
    renderUiMakerCanvas();
    syncUiMakerInspector();
  };
  const onUp = () => {
    uiSnapGuides = [];
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    renderUiMakerCanvas();
    if (typeof pushUiHistory === "function") pushUiHistory();
  };
  window.addEventListener("pointermove", onMove);
  window.addEventListener("pointerup", onUp);
}

function renderFreeLayerEl(layer, idx, isSel, scale) {
  const el = document.createElement("div");
  el.className = "ui-free-layer" + (isSel ? " selected" : "");
  el.style.left = `${layer.x}px`;
  el.style.top = `${layer.y}px`;
  el.style.width = `${layer.w}px`;
  el.style.height = `${layer.h}px`;

  const top = safeCssColor(layer.bg_top || "#167ad0");
  const bot = safeCssColor(layer.bg_bot || "#084b96");
  const brd = safeCssColor(layer.border || "#4cc0ff");
  const fg = safeCssColor(layer.fg || "#ffffff");
  const acc = safeCssColor(layer.accent || brd);
  const fsz = Math.max(10, (layer.font_scale || 3) * 6);
  const bw = Math.max(2, layer.stroke_px || 2);
  const pat = layer.pattern || "";
  const anim = layer.anim || "";
  if (pat === "studs") el.classList.add("ui-pat-studs");
  if (pat === "rainbow") el.classList.add("ui-pat-rainbow");
  if (pat === "stripes") el.classList.add("ui-pat-stripes");
  if (anim === "bob") el.classList.add("ui-anim-bob");
  if (anim === "pulse") el.classList.add("ui-anim-pulse");
  if (anim === "hover" || layer.kind === "button") el.classList.add("ui-anim-hover");

  if (layer.radius_px > 0 && !layer.skew_px) el.style.borderRadius = `${layer.radius_px}px`;
  if (layer.skew_px) {
    const skewDeg = (Math.atan2(-layer.skew_px, Math.max(1, layer.h || 40)) * 180) / Math.PI;
    el.style.transform = `skewX(${skewDeg.toFixed(2)}deg)`;
  }
  if (layer.kind === "panel") {
    el.style.setProperty("--ui-layer-grad", `linear-gradient(180deg, ${top}, ${bot})`);
    el.style.background = `linear-gradient(180deg, ${top}, ${bot})`;
    el.style.border = `${bw}px solid ${brd}`;
    if (layer.shadow) el.style.boxShadow = "4px 6px 12px rgba(0,0,0,0.42)";
    let inner = "";
    if (layer.text) {
      inner += `<div style="padding:8px 10px;color:${fg};font-weight:900;font-size:${fsz}px;text-shadow:-2px -2px 0 #140b06,2px 2px 0 #140b06">${escHtml(layer.text).replace(/\n/g, "<br>")}</div>`;
    }
    if (layer.sub_text) {
      inner += `<div style="position:absolute;top:10px;right:14px;color:${fg};font-weight:900;font-size:${Math.max(12, fsz - 2)}px;text-shadow:-2px -2px 0 #140b06,2px 2px 0 #140b06">${escHtml(layer.sub_text)}</div>`;
    }
    if (inner) el.innerHTML = inner;
  } else if (layer.kind === "button") {
    el.style.setProperty("--ui-layer-grad", `linear-gradient(180deg, ${top}, ${bot})`);
    el.style.background = `linear-gradient(180deg, ${top}, ${bot})`;
    el.style.border = `${bw}px solid ${brd}`;
    el.style.boxShadow = "inset 0 3px 0 rgba(255,255,255,0.28), inset 0 -4px 0 rgba(0,0,0,0.32), 2px 4px 8px rgba(0,0,0,0.38)";
    el.style.display = "grid";
    el.style.placeItems = "center";
    el.innerHTML = `<span style="color:${fg};font-weight:900;font-size:${fsz}px;text-shadow:-2px -2px 0 #140b06,2px -2px 0 #140b06,-2px 2px 0 #140b06,2px 2px 0 #140b06">${escHtml(layer.text || "BUTTON")}</span>`;
  } else if (layer.kind === "bar") {
    const pct = Math.round(Math.max(0, Math.min(1, layer.value ?? 0.75)) * 100);
    el.style.background = "#0a101c";
    el.style.border = `2px solid ${brd}`;
    el.style.display = "flex";
    el.style.alignItems = "center";
    el.innerHTML = `<div style="position:absolute;inset:2px auto 2px 2px;width:calc(${pct}% - 4px);background:${acc}"></div>`
      + `<span style="position:relative;z-index:2;padding-left:8px;color:${fg};font-weight:800;font-size:${Math.max(10, Math.round(layer.h * 0.48))}px;text-shadow:0 1px 2px #000">${escHtml(layer.text)}</span>`;
  } else if (layer.kind === "radial") {
    const deg = Math.round(Math.max(0, Math.min(1, layer.value ?? 0.75)) * 360);
    el.style.borderRadius = "50%";
    el.style.background = `conic-gradient(${acc} 0deg ${deg}deg, #121c2c ${deg}deg 360deg)`;
    el.style.display = "grid";
    el.style.placeItems = "center";
    el.innerHTML = `<div style="width:62%;height:62%;border-radius:50%;background:#09101c;display:grid;place-items:center;color:${fg};font-weight:900;font-size:${fsz}px;text-shadow:0 2px 0 #000">${escHtml(layer.text)}</div>`;
  } else if (layer.kind === "divider") {
    el.style.background = brd;
  } else if (layer.kind === "badge") {
    el.style.background = `linear-gradient(180deg, ${top}, ${bot})`;
    el.style.border = `2px solid ${brd}`;
    el.style.display = "grid";
    el.style.placeItems = "center";
    el.innerHTML = `<span style="color:${fg};font-weight:900;font-size:${fsz}px;text-shadow:0 2px 0 #080b12">${escHtml(layer.text)}</span>`;
  } else if (layer.kind === "text") {
    el.style.display = "flex";
    el.style.alignItems = "center";
    const fw = layer.font_style === "bold" ? "900" : "700";
    const ls = layer.font_style === "bold" ? "0.06em" : "0";
    el.innerHTML = `<span style="color:${fg};font-weight:${fw};letter-spacing:${ls};font-size:${fsz}px;text-shadow:-2px -2px 0 #080b12,2px 2px 0 #080b12">${escHtml(layer.text)}</span>`;
  } else if (layer.kind === "image") {
    el.style.display = "grid";
    el.style.placeItems = "center";
    const safeB64 = typeof layer.image_b64 === "string"
      && /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=\s]+$/.test(layer.image_b64.trim());
    if (safeB64) {
      const img = document.createElement("img");
      img.src = layer.image_b64.trim();
      img.style.cssText = "width:100%;height:100%;object-fit:contain;pointer-events:none;";
      el.appendChild(img);
    } else {
      el.innerHTML = `<span class="muted">PNG</span>`;
    }
  } else if (layer.kind === "icon3d" || layer.kind === "slot") {
    if (layer.kind === "slot") {
      el.style.background = `linear-gradient(180deg, ${top}, ${bot})`;
      el.style.border = `${Math.max(3, bw)}px solid ${acc}`;
    }
    const url = getIconUrl(layer.preset, layer.dsl, layer.yaw, layer.pitch);
    el.style.display = "grid";
    el.style.placeItems = "center";
    if (url === "__POST_DSL__") {
      const img = document.createElement("img");
      img.style.cssText = "width:94%;height:94%;object-fit:contain;pointer-events:none;filter:drop-shadow(3px 5px 2px rgba(3,12,30,.5))";
      el.appendChild(img);
      requestDslIconBlob(layer.dsl, img);
    } else {
      el.innerHTML = url ? `<img src="${url}" style="width:94%;height:94%;object-fit:contain;pointer-events:none;filter:drop-shadow(3px 5px 2px rgba(3,12,30,.5))" />` : `<span class="muted">${layer.kind === "slot" ? escHtml(layer.text || "SLOT") : "3D"}</span>`;
    }
    el.ondblclick = (ev) => { ev.stopPropagation(); loadSelectedUi3dModel(); };
  } else if (layer.kind === "input" || layer.kind === "toggle" || layer.kind === "slider" || layer.kind === "tooltip" || layer.kind === "dialogue" || layer.kind === "minimap" || layer.kind === "skill_node") {
    el.style.background = `linear-gradient(180deg, ${top}, ${bot})`;
    el.style.border = `${bw}px solid ${acc}`;
    el.style.display = "flex";
    el.style.alignItems = "center";
    el.style.padding = "0 10px";
    el.innerHTML = `<span style="color:${fg};font-weight:700;font-size:${Math.max(11, fsz - 2)}px">${escHtml(layer.text || layer.extra || layer.kind.toUpperCase())}</span>`;
  }

  if (isSel) {
    const tag = document.createElement("div");
    tag.className = "ui-coord-tag";
    tag.textContent = `${layer.id} (${layer.x},${layer.y} ${layer.w}x${layer.h})`;
    el.appendChild(tag);
    const h = document.createElement("div");
    h.className = "ui-resize-handle";
    h.onpointerdown = (ev) => startLayerDrag(ev, idx, "resize", scale);
    el.appendChild(h);
  }
  el.onpointerdown = (ev) => {
    uiMakerState.selKind = "layer";
    uiMakerState.selectedIdx = idx;
    renderUiMakerSidebar();
    syncUiMakerInspector();
    startLayerDrag(ev, idx, "move", scale);
  };
  return el;
}

function renderUiMakerCanvas() {
  const s = uiMakerState.spec;
  const board = $("uiArtboard");
  const wrap = $("uiArtboardWrap");
  if (!s || !board || !wrap) return;

  const d = computeArtboardDims(s);
  const stage = $("uiCenterStage");
  const availW = Math.max(480, (stage?.clientWidth || 900) - 48);
  const scale = uiMakerState.zoom === "fit" ? Math.min(1, availW / d.totalW) : Number(uiMakerState.zoom) || 0.75;

  board.style.width = `${d.totalW}px`;
  board.style.height = `${d.totalH}px`;
  board.style.padding = `${d.pad}px`;
  board.classList.toggle("ui-pat-studs", s.theme.name === "roblox_sim");
  board.style.setProperty("--ui-layer-grad", `linear-gradient(180deg, ${safeCssColor(s.theme.outer_bg)}, ${safeCssColor(s.theme.outer_border)})`);
  board.style.setProperty("--ui-outer-bg", safeCssColor(s.theme.outer_bg));
  board.style.setProperty("--ui-outer-border", safeCssColor(s.theme.outer_border));
  board.style.setProperty("--ui-outer-hi", safeCssColor(s.theme.outer_border_hi));
  board.style.setProperty("--ui-card-top", safeCssColor(s.theme.card_bg_top));
  board.style.setProperty("--ui-card-bot", safeCssColor(s.theme.card_bg_bot));
  board.style.setProperty("--ui-card-border", safeCssColor(s.theme.card_border));
  board.style.setProperty("--ui-corner", safeCssColor(s.theme.card_corner_accent));
  board.style.setProperty("--ui-badge-fg", safeCssColor(s.theme.badge_fg));
  board.style.setProperty("--ui-cut", `${s.theme.corner_cut_px || 0}px`);

  wrap.style.width = `${Math.round(d.totalW * scale)}px`;
  wrap.style.height = `${Math.round(d.totalH * scale)}px`;
  board.style.transform = `scale(${scale})`;
  board.style.transformOrigin = "top left";

  board.innerHTML = "";
  const stack = document.createElement("div");
  stack.style.display = "flex";
  stack.style.flexDirection = "column";
  stack.style.gap = `${d.gap}px`;

  if (s.header) {
    const hdr = document.createElement("div");
    hdr.className = "ui-hdr-bar";
    hdr.style.height = `${d.hdrH}px`;
    hdr.style.background = `linear-gradient(180deg, ${safeCssColor(s.header.bg_top || s.theme.card_bg_top)}, ${safeCssColor(s.header.bg_bot || s.theme.card_bg_bot)})`;
    const pills = (s.header.pills || []).map(([lbl, col]) => `<span class="ui-hdr-pill" style="color:${safeCssColor(col)}">${escHtml(lbl)}</span>`).join("");
    hdr.innerHTML = `<div><span class="ui-hdr-title">${escHtml(s.header.title)}</span><span class="ui-hdr-sub">${escHtml(s.header.subtitle || "")}</span></div><div class="ui-hdr-pills">${pills}</div>`;
    stack.appendChild(hdr);
  }

  if (s.tab_bar && s.tab_bar.tabs?.length) {
    const tb = document.createElement("div");
    tb.className = "ui-tab-bar";
    tb.style.height = `${d.tabH}px`;
    s.tab_bar.tabs.forEach((lbl, i) => {
      const b = document.createElement("div");
      b.className = "ui-tab-btn" + (i === (s.tab_bar.active || 0) ? " active" : "");
      b.textContent = lbl;
      b.onclick = () => { s.tab_bar.active = i; renderUiMakerCanvas(); };
      tb.appendChild(b);
    });
    stack.appendChild(tb);
  }

  if (s.cards.length) {
    const grid = document.createElement("div");
    grid.className = "ui-cards-grid";
    grid.style.gridTemplateColumns = `repeat(${d.cols}, ${d.cw}px)`;
    grid.style.gap = `${d.gap}px`;
    s.cards.forEach((card, idx) => {
      const slot = document.createElement("div");
      const isSel = uiMakerState.selKind === "card" && uiMakerState.selectedIdx === idx;
      slot.className = "armory-slot" + (isSel ? " selected" : "");
      slot.style.width = `${d.cw}px`;
      slot.style.height = `${d.ch}px`;
      if (card.rarity) {
        slot.style.setProperty("--slot-border", safeCssColor(card.rarity));
        slot.style.setProperty("--slot-corner", safeCssColor(card.rarity));
      }
      const url = getIconUrl(card.preset, card.dsl, card.yaw, card.pitch);
      const sub = card.sub_badge ? `<span class="armory-sub" style="color:${safeCssColor(card.rarity || s.theme.card_corner_accent)}">${escHtml(card.sub_badge)}</span>` : "";
      const imgStyle = `transform:translate(${Math.round((card.offset_x || 0) * 100)}%,${Math.round((card.offset_y || 0) * 100)}%) scale(${card.scale ?? 1})`;
      if (url === "__POST_DSL__") {
        slot.innerHTML = `<span class="armory-badge">${escHtml(card.badge)}</span><img alt="${escHtml(card.title)}" style="${imgStyle}" />${sub}`;
        requestDslIconBlob(card.dsl, slot.querySelector("img"));
      } else {
        slot.innerHTML = `<span class="armory-badge">${escHtml(card.badge)}</span>${url ? `<img src="${url}" alt="${escHtml(card.title)}" style="${imgStyle}" loading="lazy" />` : ""}${sub}`;
      }
      slot.onclick = () => {
        uiMakerState.selKind = "card";
        uiMakerState.selectedIdx = idx;
        renderUiMakerCanvas();
        renderUiMakerSidebar();
        syncUiMakerInspector();
      };
      slot.ondblclick = () => loadSelectedUi3dModel();
      grid.appendChild(slot);
    });
    stack.appendChild(grid);
  }

  if (s.footer) {
    const ft = document.createElement("div");
    ft.className = "ui-footer-bar";
    ft.style.height = `${d.footH}px`;
    const statsHtml = (s.footer.stats || []).map(([lbl, val, col]) =>
      `<div class="ui-stat-track"><div class="ui-stat-fill" style="width:${Math.round((val || 0) * 100)}%;background:${safeCssColor(col)}"></div><span>${escHtml(lbl)}</span></div>`
    ).join("");
    const sec = s.footer.sec_label ? `<button class="ui-bevel-btn" style="background:${safeCssColor(s.footer.sec_color || "#f59e0b")}">${escHtml(s.footer.sec_label)}</button>` : "";
    const cta = s.footer.cta_label ? `<button class="ui-bevel-btn" style="background:${safeCssColor(s.footer.cta_color || "#22c55e")}">${escHtml(s.footer.cta_label)}</button>` : "";
    ft.innerHTML = `<div class="ui-stat-col">${statsHtml}</div><div class="ui-cta-row">${sec}${cta}</div>`;
    stack.appendChild(ft);
  }
  board.appendChild(stack);

  (s.layers || []).forEach((layer, idx) => {
    if (!layer.visible) return;
    const isSel = uiMakerState.selKind === "layer" && uiMakerState.selectedIdx === idx;
    board.appendChild(renderFreeLayerEl(layer, idx, isSel, scale));
  });

  for (const g of uiSnapGuides) {
    const ln = document.createElement("div");
    ln.className = "ui-snap-guide " + g.dir;
    if (g.dir === "v") ln.style.left = `${g.pos}px`;
    else ln.style.top = `${g.pos}px`;
    board.appendChild(ln);
  }

  if (uiMakerState.refUrl && uiMakerState.refOpacity > 0) {
    const ov = document.createElement("img");
    ov.className = "ui-ref-overlay";
    ov.src = uiMakerState.refUrl;
    ov.style.opacity = String(uiMakerState.refOpacity / 100);
    ov.style.mixBlendMode = uiMakerState.refBlend || "normal";
    board.appendChild(ov);
  }
}

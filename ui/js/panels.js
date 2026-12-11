// MeshForge Studio — Outliner, Materials, VFX & Rig Inspectors
function renderUI() {
  const s = state.scene;
  if (!s) return;
  $("envSelect").value = s.env || "studio";
  $("objCount").textContent = s.objects.length;

  const m = state.summary.match(/dsl~(\d+)tok \(vs OBJ~(\d+)tok\)/);
  if (m) {
    const d = Number(m[1]), o = Math.max(1, Number(m[2]));
    $("tokenPill").textContent = `DSL ~${d} tok vs OBJ ~${o} tok (-${Math.max(0, (1 - d / o) * 100).toFixed(1)}%)`;
  }

  // Timeline bar sync
  const tl = s.timeline || { duration: 2.4, active_clip: "main" };
  $("tlDur").value = Number(tl.duration || 2.4).toFixed(1);
  const clipKeys = Object.keys(s.clips || {});
  const clipSel = $("tlClipSelect");
  clipSel.innerHTML = clipKeys.length
    ? clipKeys.map((k) => `<option value="${escHtml(k)}">${escHtml(k)}</option>`).join("")
    : `<option value="main">main</option>`;
  if (clipKeys.includes(tl.active_clip)) clipSel.value = tl.active_clip;
  renderDopeSheet();

  // Outliner
  const out = $("outlinerList");
  out.innerHTML = "";
  for (const obj of s.objects) {
    const div = document.createElement("div");
    div.className = "list-item" + (obj.id === state.selectedId ? " selected" : "");
    div.innerHTML = `<span class="kind">${escHtml(obj.kind)}</span><span class="name">${escHtml(obj.id)}</span>`;
    const btnVis = document.createElement("button");
    btnVis.className = "icon-btn";
    btnVis.title = obj.visible ? "Ocultar" : "Mostrar";
    btnVis.innerHTML = obj.visible
      ? `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>`
      : `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94"/><line x1="1" y1="1" x2="23" y2="23"/></svg>`;
    btnVis.onclick = (e) => { e.stopPropagation(); execDsl(`${obj.visible ? "hide" : "show"} ${obj.id}`, false); };
    div.appendChild(btnVis);
    div.onclick = () => { state.selectedId = obj.id; renderUI(); };
    out.appendChild(div);
  }

  // Materials list
  const mlist = $("materialList");
  const matKeys = Object.keys(s.materials || {});
  mlist.innerHTML = "";
  for (const mk of matKeys) {
    const mat = s.materials[mk];
    const div = document.createElement("div");
    div.className = "list-item";
    const tag = mat.vfx ? `vfx:${mat.vfx}` : (mat.texture ? mat.texture.kind : "pbr");
    div.innerHTML = `<span class="swatch" style="background:${safeCssColor(mat.color)}"></span><span class="name">${escHtml(mk)}</span><span class="kind">${escHtml(tag)}</span>`;
    div.onclick = () => {
      if (mat.vfx) { state.selectedVfx = mat.vfx; renderVfxUI(); switchTab("vfx"); }
      else { $("texMatSelect").value = mk; loadMatEditor(mk); switchTab("mat"); }
    };
    mlist.appendChild(div);
  }

  const fillSel = (sel, keys) => {
    const prev = sel.value;
    sel.innerHTML = keys.map((k) => `<option value="${escHtml(k)}">${escHtml(k)}</option>`).join("");
    if (keys.includes(prev)) sel.value = prev;
  };
  fillSel($("inpObjMat"), matKeys);
  fillSel($("texMatSelect"), matKeys);
  fillSel($("csgTargetSelect"), s.objects.filter((o) => o.id !== state.selectedId).map((o) => o.id));

  const selObj = s.objects.find((o) => o.id === state.selectedId);
  if (selObj) {
    $("objInspectorEmpty").classList.add("hidden"); $("objInspector").classList.remove("hidden");
    $("modEmpty").classList.add("hidden"); $("modPanel").classList.remove("hidden");
    $("inpObjId").value = selObj.id; $("inpObjKind").textContent = selObj.kind;
    $("inpObjMat").value = selObj.material; $("inpObjParams").value = (selObj.params || []).join(",");
    const fmtNum = (n) => Number(Number(n || 0).toFixed(3));
    $("posX").value = fmtNum(selObj.pos[0]); $("posY").value = fmtNum(selObj.pos[1]); $("posZ").value = fmtNum(selObj.pos[2]);
    $("rotX").value = fmtNum(selObj.rot[0]); $("rotY").value = fmtNum(selObj.rot[1]); $("rotZ").value = fmtNum(selObj.rot[2]);
    $("sclX").value = fmtNum(selObj.scale[0]); $("sclY").value = fmtNum(selObj.scale[1]); $("sclZ").value = fmtNum(selObj.scale[2]);
    if ($("inpObjCol")) $("inpObjCol").value = selObj.collider || "none";
    $("activeModList").innerHTML = selObj.mods.length
      ? selObj.mods.map((md) => `<div class="mod-chip"><span>${escHtml(md)}</span></div>`).join("")
      : `<div class="muted">No modifiers</div>`;
    if ($("objMorphList")) {
      const ms = selObj.morphs || [];
      $("objMorphList").innerHTML = ms.length
        ? ms.map((mp) => `<div class="mod-chip"><span>morph: ${escHtml(mp.name)} (${escHtml(mp.kind)} ${escHtml(mp.amount)})</span></div>`).join("")
        : "";
    }
  } else {
    $("objInspectorEmpty").classList.remove("hidden"); $("objInspector").classList.add("hidden");
    $("modEmpty").classList.remove("hidden"); $("modPanel").classList.add("hidden");
  }
  if ($("texMatSelect").value) loadMatEditor($("texMatSelect").value);
  renderVfxUI();
  renderRigUI();
}

// --- AAA VFX Layer Stack Studio UI ---
function renderVfxUI() {
  const stacks = state.scene?.vfx_stacks || {};
  const keys = Object.keys(stacks);
  const sel = $("vfxStackSelect");
  sel.innerHTML = keys.length
    ? keys.map((k) => `<option value="${escHtml(k)}">${escHtml(k)}</option>`).join("")
    : `<option value="">(no VFX stack)</option>`;
  if (!keys.includes(state.selectedVfx)) state.selectedVfx = keys[0] || null;
  if (state.selectedVfx) sel.value = state.selectedVfx;

  const stack = state.selectedVfx ? stacks[state.selectedVfx] : null;
  const list = $("vfxLayerList");
  list.innerHTML = "";
  if (!stack) {
    $("vfxPreviewImg").removeAttribute("src");
    state.lastVfxPreviewKey = "";
    $("vfxLayerEditor").classList.add("hidden");
    list.innerHTML = `<div class="empty-msg">Click + VFX or Load a template.</div>`;
    return;
  }

  $("vfxStackBlend").value = stack.blend || "add";
  $("vfxStackDur").value = Number(stack.duration || 2.2).toFixed(1);
  const vfxTabVisible = $("tab-vfx")?.classList.contains("active");
  const previewKey = `${stack.id}:${state.scene.version}`;
  if (vfxTabVisible && previewKey !== state.lastVfxPreviewKey) {
    state.lastVfxPreviewKey = previewKey;
    $("vfxPreviewImg").src = `/api/vfx/preview.png?name=${encodeURIComponent(stack.id)}&t=${(state.animTime % (stack.duration || 2.2)).toFixed(2)}&res=128&v=${state.scene.version}`;
  }

  const layers = stack.layers || [];
  if (!layers.some((l) => l.id === state.selectedVfxLayer)) state.selectedVfxLayer = layers[0]?.id || null;

  for (const l of layers) {
    const row = document.createElement("div");
    row.className = "vfx-layer-row" + (l.id === state.selectedVfxLayer ? " selected" : "") + (l.enabled === false ? " off" : "");
    const intTag = l.interval > 0 ? `@${l.interval}s` : (l.dur > 0 ? `${l.dur}s` : "loop");
    row.innerHTML = `<span class="ltag">${escHtml(l.blend)}</span><span class="lname">${escHtml(l.id)} (${escHtml(l.pattern)})</span><span class="ltag">${escHtml(intTag)}</span>`;
    const mkBtn = (txt, fn) => {
      const b = document.createElement("button");
      b.className = "icon-btn"; b.textContent = txt;
      b.onclick = (e) => { e.stopPropagation(); fn(); };
      row.appendChild(b);
    };
    mkBtn(l.enabled === false ? "-" : "O", () => execDsl(`vfx ${stack.id} toggle ${l.id}`, false));
    mkBtn("^", () => execDsl(`vfx ${stack.id} move ${l.id} up`, false));
    mkBtn("x", () => execDsl(`vfx ${stack.id} del ${l.id}`, false));
    row.onclick = () => { state.selectedVfxLayer = l.id; renderVfxUI(); };
    list.appendChild(row);
  }

  const editL = layers.find((l) => l.id === state.selectedVfxLayer);
  if (editL) {
    $("vfxLayerEditor").classList.remove("hidden");
    $("vfxEditLid").textContent = editL.id;
    $("vfxPat").value = editL.pattern;
    $("vfxBlend").value = editL.blend;
    $("vfxC1").value = editL.c1.slice(0, 7);
    $("vfxC2").value = editL.c2.slice(0, 7);
    if ($("vfxUseC3")) $("vfxUseC3").checked = !!editL.c3;
    if ($("vfxC3")) $("vfxC3").value = (editL.c3 || "#ffffff").slice(0, 7);
    $("vfxPolar").checked = !!editL.polar;
    if ($("vfxTile")) $("vfxTile").checked = !!editL.tile;
    if ($("vfxBb")) $("vfxBb").checked = !!editL.blackbody;
    $("vfxSu").value = editL.scale[0]; $("vfxSv").value = editL.scale[1];
    $("vfxPu").value = editL.pan[0]; $("vfxPv").value = editL.pan[1];
    $("vfxRot").value = editL.rot; $("vfxWarp").value = editL.warp;
    if ($("vfxCurl")) $("vfxCurl").value = editL.curl ?? 0;
    if ($("vfxCel")) $("vfxCel").value = editL.cel ?? 0;
    if ($("vfxContrast")) $("vfxContrast").value = editL.contrast ?? 1;
    if ($("vfxRim")) $("vfxRim").value = editL.rim ?? 0;
    $("vfxStart").value = editL.start; $("vfxDur").value = editL.dur;
    $("vfxInterval").value = editL.interval;
    if ($("vfxFi")) $("vfxFi").value = editL.fade_in ?? 0.12;
    if ($("vfxFo")) $("vfxFo").value = editL.fade_out ?? 0.25;
    $("vfxErode").value = editL.erode;
    $("vfxEdge").value = editL.edge_glow; $("vfxInt").value = editL.intensity;
    $("vfxOp").value = editL.opacity; $("vfxSeed").value = editL.seed;
  } else {
    $("vfxLayerEditor").classList.add("hidden");
  }

  // 3D Particle Emitters list + interactive inspector
  const emList = $("emitterList");
  if (emList) {
    const ems = state.scene?.emitters || [];
    if (!ems.some((e) => e.id === state.selectedEmitter)) state.selectedEmitter = ems[0]?.id || null;
    emList.innerHTML = "";
    for (const em of ems) {
      const r = document.createElement("div");
      r.className = "vfx-layer-row" + (em.id === state.selectedEmitter ? " selected" : "");
      r.innerHTML = `<span class="ltag">${escHtml(em.shape)}</span><span class="lname">${escHtml(em.id)} (${escHtml(em.count)}p)</span><span class="ltag">${em.interval > 0 ? `@${escHtml(em.interval)}s` : "flow"}</span>`;
      const del = document.createElement("button");
      del.className = "icon-btn"; del.textContent = "x";
      del.onclick = (ev) => { ev.stopPropagation(); execDsl(`emitter del ${em.id}`, false); };
      r.onclick = () => { state.selectedEmitter = em.id; renderVfxUI(); };
      r.appendChild(del);
      emList.appendChild(r);
    }
    const ed = $("emitterEditor");
    const selEm = ems.find((e) => e.id === state.selectedEmitter);
    if (ed && selEm) {
      ed.classList.remove("hidden");
      $("emEditId").textContent = selEm.id;
      $("emCount").value = selEm.count;
      $("emSpeed").value = selEm.speed;
      $("emDrag").value = selEm.drag ?? 0.4;
      $("emPull").value = selEm.attract_strength ?? 0;
      $("emVortex").value = selEm.vortex ?? 0;
      $("emTurb").value = selEm.turbulence ?? 0;
      $("emCurve").value = selEm.size_curve || "linear";
      $("emOrient").value = selEm.orient || "auto";
    } else if (ed) {
      ed.classList.add("hidden");
    }
  }
}

// --- Character Rig & Pose Studio UI ---
function renderRigUI() {
  const rigs = state.scene?.rigs || {};
  const keys = Object.keys(rigs);
  const sel = $("rigSelect");
  sel.innerHTML = keys.length
    ? keys.map((k) => `<option value="${escHtml(k)}">${escHtml(k)} (${rigs[k].bones.length}b)</option>`).join("")
    : `<option value="">(no rig)</option>`;
  if (!keys.includes(state.selectedRig)) state.selectedRig = keys[0] || null;
  if (state.selectedRig) sel.value = state.selectedRig;

  const rig = state.selectedRig ? rigs[state.selectedRig] : null;
  const blist = $("boneList");
  blist.innerHTML = "";
  if (!rig) {
    $("boneEditor").classList.add("hidden");
    blist.innerHTML = `<div class="empty-msg">Click + Humanoid or + Quadruped.</div>`;
    return;
  }
  if (!rig.bones.some((b) => b.name === state.selectedBone)) state.selectedBone = rig.bones[0]?.name || null;

  for (const b of rig.bones) {
    const div = document.createElement("div");
    div.className = "bone-item" + (b.name === state.selectedBone ? " selected" : "");
    div.innerHTML = `<span>${b.parent ? "  |- " : ""}${escHtml(b.name)}</span><span class="muted">${b.rot.map((v) => Math.round(v)).join(",")}</span>`;
    div.onclick = () => { state.selectedBone = b.name; renderRigUI(); };
    blist.appendChild(div);
  }

  const bone = rig.bones.find((b) => b.name === state.selectedBone);
  if (bone) {
    $("boneEditor").classList.remove("hidden");
    $("poseBoneName").textContent = bone.name;
    $("boneRx").value = bone.rot[0]; $("valBoneRx").textContent = Math.round(bone.rot[0]);
    $("boneRy").value = bone.rot[1]; $("valBoneRy").textContent = Math.round(bone.rot[1]);
    $("boneRz").value = bone.rot[2]; $("valBoneRz").textContent = Math.round(bone.rot[2]);
  } else {
    $("boneEditor").classList.add("hidden");
  }
}

function renderDopeSheet() {
  const track = $("dopeSheetTrack");
  const s = state.scene;
  if (!track || !s) return;
  track.innerHTML = "";
  const tl = s.timeline || { duration: 2.4, active_clip: "main" };
  const dur = Math.max(0.1, tl.duration || 2.4);
  const clip = s.clips?.[tl.active_clip];
  if (!clip) return;

  const seen = new Map();
  for (const tr of clip.tracks || []) {
    const isBone = tr.target.includes(":");
    for (const k of tr.keys || []) {
      const bucket = `${isBone ? "b" : "o"}:${Math.round(k.time * 50)}`;
      if (!seen.has(bucket)) seen.set(bucket, { time: k.time, isBone, target: tr.target, prop: tr.prop, ease: k.ease, count: 1 });
      else seen.get(bucket).count += 1;
    }
  }
  for (const item of seen.values()) {
    const dot = document.createElement("div");
    dot.className = "ds-key" + (item.isBone ? "" : " obj");
    dot.style.left = `${Math.max(1, Math.min(99, (item.time / dur) * 100))}%`;
    dot.title = `${item.target} (${item.prop}) @ ${item.time.toFixed(2)}s [${item.ease}] (${item.count} tracks) — Click: jump, Right-click: delete`;
    dot.onclick = () => {
      state.playing = false;
      $("tlPlay").textContent = "Play";
      $("btnPlay").classList.remove("active");
      state.animTime = item.time;
      $("tlScrub").value = Math.round((item.time / dur) * 1000);
      $("tlTimeLabel").textContent = `${item.time.toFixed(2)} / ${dur.toFixed(2)}s`;
    };
    dot.oncontextmenu = (e) => {
      e.preventDefault();
      execDsl(`key del ${item.target} all ${item.time.toFixed(3)}`, false);
    };
    track.appendChild(dot);
  }
  for (const ev of clip.events || []) {
    const pin = document.createElement("div");
    pin.className = "ds-evt";
    pin.style.left = `${Math.max(1, Math.min(99, (ev.time / dur) * 100))}%`;
    pin.title = `Event: ${ev.name}(${ev.arg || ""}) @ ${ev.time.toFixed(2)}s — Right-click: delete`;
    pin.onclick = () => { state.animTime = ev.time; };
    pin.oncontextmenu = (e) => {
      e.preventDefault();
      execDsl(`event del ${tl.active_clip} ${ev.time.toFixed(3)} ${ev.name}`, false);
    };
    track.appendChild(pin);
  }
}

function loadMatEditor(matId) {
  const mat = state.scene?.materials?.[matId];
  if (!mat) return;
  $("matColor").value = mat.color?.startsWith("#") ? mat.color.slice(0, 7) : "#b8c0cc";
  $("matEmissive").value = mat.emissive?.startsWith("#") ? mat.emissive.slice(0, 7) : "#000000";
  $("matRough").value = mat.roughness; $("valRough").textContent = Number(mat.roughness).toFixed(2);
  $("matMetal").value = mat.metallic; $("valMetal").textContent = Number(mat.metallic).toFixed(2);
  if ($("matCC")) { $("matCC").value = mat.clearcoat || 0; $("valCC").textContent = Number(mat.clearcoat || 0).toFixed(2); }
  $("matEmInt").value = mat.emissive_intensity; $("valEmInt").textContent = Number(mat.emissive_intensity).toFixed(2);
  if ($("matTransm")) { $("matTransm").value = mat.transmission || 0; $("valTransm").textContent = Number(mat.transmission || 0).toFixed(2); }
  if ($("matShade")) $("matShade").value = mat.shade || "pbr";
  if ($("matOutline")) { $("matOutline").value = mat.outline || 0; $("valOutline").textContent = Number(mat.outline || 0).toFixed(3); }
  if (mat.texture) {
    $("texKind").value = mat.texture.kind;
    $("texC1").value = mat.texture.c1.slice(0, 7); $("texC2").value = mat.texture.c2.slice(0, 7);
    $("texScale").value = mat.texture.scale; $("valTexScale").textContent = mat.texture.scale;
    $("texBump").value = mat.texture.bump; $("valTexBump").textContent = Number(mat.texture.bump).toFixed(2);
    $("texSeed").value = mat.texture.seed;
    updateTexPreviews();
  } else {
    $("texKind").value = "none";
    $("prevAlbedo").removeAttribute("src"); $("prevNormal").removeAttribute("src"); $("prevRough").removeAttribute("src");
  }
}

function buildTexRecipeFromUI() {
  const k = $("texKind").value;
  return k === "none" ? "none" : `${k}:${$("texC1").value},${$("texC2").value},s=${$("texScale").value},b=${$("texBump").value},seed=${$("texSeed").value},res=128`;
}
function updateTexPreviews() {
  const r = buildTexRecipeFromUI();
  if (r === "none") return;
  const enc = encodeURIComponent(r);
  $("prevAlbedo").src = `/api/tex?r=${enc}&map=albedo`;
  $("prevNormal").src = `/api/tex?r=${enc}&map=normal`;
  $("prevRough").src = `/api/tex?r=${enc}&map=roughness`;
}
function switchTab(tabName) {
  document.querySelectorAll(".tab").forEach((t) => t.classList.toggle("active", t.dataset.tab === tabName));
  document.querySelectorAll(".tab-content").forEach((c) => c.classList.toggle("active", c.id === `tab-${tabName}`));
}

// --- Wire Events ---
document.querySelectorAll(".tab").forEach((t) => t.addEventListener("click", () => switchTab(t.dataset.tab)));
document.querySelectorAll(".btn-seg").forEach((b) => {
  b.addEventListener("click", () => {
    state.shadeMode = b.dataset.shade;
    document.querySelectorAll(".btn-seg").forEach((x) => x.classList.toggle("active", x === b));
  });
});

$("addPrimSelect").addEventListener("change", (e) => {
  const kind = e.target.value;
  if (!kind) return;
  const id = `${kind}_${state.objCounter++}`;
  let cmd = `${kind} ${id} @0,0.6,0`;
  if (kind === "lathe") cmd = `lathe ${id} 0,0;0.45,0;0.3,0.4;0.5,0.9;0.38,1.15;0,1.15 24 @0,0,0`;
  if (kind === "tube") cmd = `tube ${id} -1,0.2,0;0,0.9,0.4;1,0.2,0 0.1 12 @0,0,0`;
  if (kind === "spline") cmd = `spline ${id} "0,0,0,0.18|0.15,0.6,0.12,0.12|-0.1,1.3,0,0.04" 14 @0,0,0`;
  if (kind === "sweep") cmd = `sweep ${id} "0,0,0,1|0,0.7,0.15,0.9|0,1.5,0,0.2" profile=blade w=0.22 h=0.06 @0,0,0`;
  if (kind === "loft") cmd = `loft ${id} "-0.6:0,-0.2;0.3,-0.15;0.35,0.15;0,0.3;-0.35,0.15;-0.3,-0.15|0:0,-0.3;0.45,-0.2;0.5,0.25;0,0.45;-0.5,0.25;-0.45,-0.2|0.6:0,-0.15;0.2,-0.1;0.22,0.1;0,0.2;-0.22,0.1;-0.2,-0.1" 5 @0,0.6,0`;
  if (kind === "sdf") cmd = `sdf ${id} "sym=x|ell:0,0.8,0,0.45,0.55,0.42#4477cc|s+0.15:sph:0.32,1.1,0.1,0.22#e8b43c" 44 @0,0,0`;
  if (kind === "hair_lock") cmd = `hair_lock ${id} "0,1.4,0;0.15,1.0,0.15;0.22,0.5,0.08" w=0.16 t=0.08 @0,0,0`;
  if (kind === "text") cmd = `text ${id} "MESHFORGE" 0.25 1.0 @0,0.5,0`;
  if (kind.startsWith("vfx_")) cmd = `${kind} ${id} @0,1.0,0`;
  state.selectedId = id;
  execDsl(cmd);
  e.target.value = "";
});

$("presetSelect").addEventListener("change", (e) => {
  if (!e.target.value) return;
  const pname = e.target.value;
  state.selectedId = null;
  execDsl(`preset ${pname}`).then(() => {
    $("dslInput").value = state.dsl;
    syncCameraFromScene();
    if (pname.startsWith("vfx_")) switchTab("vfx");
    if (pname.includes("rig")) switchTab("rig");
  });
  e.target.value = "";
});

$("envSelect").addEventListener("change", (e) => execDsl(`env ${e.target.value}`, false));
$("btnUndo").onclick = () => execDsl("undo", false);
$("btnRedo").onclick = () => execDsl("redo", false);
$("btnGroundAll").onclick = () => execDsl("ground all", false);
$("btnClear").onclick = () => { state.selectedId = null; execDsl("clear"); };

$("btnExpGodot").onclick = () => window.open("/api/export/godot?name=meshforge_godot");
$("btnExpUnreal").onclick = () => window.open("/api/export/unreal?name=meshforge_ue5");
$("btnExpRoblox").onclick = () => window.open("/api/export/roblox?name=meshforge_roblox");
$("btnSyncGame").onclick = async () => {
  const dir = $("syncDir").value.trim();
  const engine = $("syncEngine").value;
  if (!dir) { $("dslLog").textContent = "Enter target game folder path first (e.g. C:\\MyGame\\assets\\hero)."; return; }
  const res = await fetch("/api/export/sync", {
    method: "POST", headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ engine, dir, name: "meshforge_asset" }),
  });
  const j = await res.json();
  $("dslLog").textContent = j.ok
    ? `SYNCED ${j.engine.toUpperCase()} -> ${j.dir} (${j.bytes} bytes)`
    : `Sync error: ${j.error}`;
};
$("btnExpGlb").onclick = () => window.open("/api/export/glb");
$("btnExpObj").onclick = () => window.open("/api/export/obj");
$("btnExpStl").onclick = () => window.open("/api/export/stl");
$("btnExpVox")?.addEventListener("click", () => window.open("/api/export/vox"));
$("btnExpPng").onclick = () => window.open("/api/render.png?res=1024&quality=high");
$("btnExpHd").onclick = () => window.open("/api/pathtrace.png?res=1280&samples=56&quality=high");
$("btnExpSheet").onclick = () => window.open("/api/render-sheet.png?res=768");
$("btnExpDsl").onclick = () => window.open("/api/export/mforge");

$("btnRunDsl").onclick = () => { const code = $("dslInput").value.trim(); if (code) execDsl(code); };
$("dslInput").addEventListener("keydown", (e) => { if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); $("btnRunDsl").click(); } });
$("btnLoadDsl").onclick = () => { $("dslInput").value = state.dsl; };
$("btnCopySpec").onclick = () => { navigator.clipboard?.writeText(state.spec); $("dslLog").textContent = "Copied MeshForge Micro-DSL Spec!"; };
$("btnCopySummary").onclick = () => { navigator.clipboard?.writeText(state.summary); $("dslLog").textContent = "Copied compact scene summary!"; };


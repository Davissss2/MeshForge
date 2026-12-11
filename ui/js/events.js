// MeshForge Studio — Event Bindings, SSE, Pixel Painter & Boot
// Timeline Bar Events
function togglePlay() {
  state.playing = !state.playing;
  $("btnPlay").classList.toggle("active", state.playing);
  $("tlPlay").textContent = state.playing ? "Pause" : "Play";
}
$("btnPlay").classList.add("active");
$("btnPlay").onclick = togglePlay;
$("tlPlay").onclick = togglePlay;
$("tlStop").onclick = () => { state.animTime = 0; $("tlScrub").value = 0; execDsl("time 0", false); };
$("tlLoop")?.addEventListener("click", (e) => {
  state.animLoop = !state.animLoop;
  e.target.classList.toggle("active", state.animLoop);
  execDsl(`timeline loop=${state.animLoop ? 1 : 0}`, false);
});
$("tlSpeed")?.addEventListener("change", (e) => { state.animSpeed = Number(e.target.value) || 1.0; });
$("tlEase")?.addEventListener("change", (e) => { state.keyEase = e.target.value || "smooth"; });
$("btnNewClip")?.addEventListener("click", () => {
  const name = window.prompt("New animation clip name:", `clip_${Object.keys(state.scene?.clips || {}).length + 1}`);
  if (name && name.trim()) execDsl(`clip ${name.trim().replace(/\s+/g, "_")} dur=${$("tlDur").value || 2.0}`);
});
$("btnAddEvent")?.addEventListener("click", () => {
  const clip = $("tlClipSelect")?.value || "main";
  const spec = window.prompt("Event name [optional arg] (e.g. footstep left):", "footstep left");
  if (!spec || !spec.trim()) return;
  const parts = spec.trim().split(/\s+/);
  execDsl(`event ${clip} ${state.animTime.toFixed(2)} ${parts[0]} ${parts.slice(1).join("_")}`);
});
$("btnExpSprite")?.addEventListener("click", () => window.open("/api/anim/spritesheet.png?cols=4&rows=2&cell=192&alpha=1"));
$("btnExpGif")?.addEventListener("click", () => window.open("/api/anim/loop.gif?res=360&frames=20&fps=15"));
$("tlScrub").addEventListener("input", (e) => {
  const dur = Math.max(0.2, state.scene?.timeline?.duration || 2.4);
  state.playing = false;
  $("tlPlay").textContent = "Play";
  $("btnPlay").classList.remove("active");
  state.animTime = (Number(e.target.value) / 1000) * dur;
  $("tlTimeLabel").textContent = `${state.animTime.toFixed(2)} / ${dur.toFixed(2)}s`;
});
$("tlScrub").addEventListener("change", () => execDsl(`time ${state.animTime.toFixed(3)}`, false));
$("tlDur").addEventListener("change", (e) => execDsl(`timeline dur=${e.target.value}`, false));
$("tlClipSelect").addEventListener("change", (e) => execDsl(`timeline clip=${e.target.value}`, false));
$("btnKeyObj").onclick = () => {
  if (!state.selectedId) return;
  const o = state.scene?.objects?.find((x) => x.id === state.selectedId);
  if (!o) return;
  const t = state.animTime.toFixed(2);
  const e = state.keyEase || "smooth";
  execDsl(`key ${o.id} pos ${t} ${o.pos.join(",")} ease=${e}; key ${o.id} rot ${t} ${o.rot.join(",")} ease=${e}; key ${o.id} scale ${t} ${o.scale.join(",")} ease=${e}`);
};
$("btnKeyBone").onclick = () => {
  if (!state.selectedRig || !state.selectedBone) return;
  const rx = $("boneRx").value, ry = $("boneRy").value, rz = $("boneRz").value;
  execDsl(`key ${state.selectedRig}:${state.selectedBone} rot ${state.animTime.toFixed(2)} ${rx},${ry},${rz} ease=${state.keyEase || "smooth"}`);
};

// Object & Modifiers Events
$("btnObjApply").onclick = () => {
  if (!state.selectedId) return;
  const id = state.selectedId;
  const pos = `${$("posX").value},${$("posY").value},${$("posZ").value}`;
  const rot = `${$("rotX").value},${$("rotY").value},${$("rotZ").value}`;
  const scl = `${$("sclX").value},${$("sclY").value},${$("sclZ").value}`;
  const mat = $("inpObjMat").value;
  const params = $("inpObjParams").value.trim();
  execDsl(`set ${id} @${pos} r=${rot} s=${scl} m=${mat}${params ? ` params=${params}` : ""}`, false);
};
$("btnObjGround").onclick = () => { if (state.selectedId) execDsl(`ground ${state.selectedId}`, false); };
$("btnObjClone").onclick = () => {
  if (!state.selectedId) return;
  const nid = `${state.selectedId}_c${state.objCounter++}`;
  execDsl(`clone ${state.selectedId} ${nid} @${Number($("posX").value) + 0.8},${$("posY").value},${$("posZ").value}`, false);
  state.selectedId = nid;
};
$("btnObjDel").onclick = () => { if (state.selectedId) { execDsl(`del ${state.selectedId}`, false); state.selectedId = null; } };
$("inpObjCol")?.addEventListener("change", (e) => { if (state.selectedId) execDsl(`collider ${state.selectedId} ${e.target.value}`, false); });
$("btnMorphInflate").onclick = () => { if (state.selectedId) execDsl(`morph ${state.selectedId} power_up inflate 0.08`); };
$("btnMorphDamage").onclick = () => { if (state.selectedId) execDsl(`morph ${state.selectedId} battle_dent damage 0.08`); };
$("btnAddSocket").onclick = () => {
  if (!state.selectedId) return;
  execDsl(`socket socket_${state.selectedId} @0,0,0 parent=${state.selectedId}`);
};
document.querySelectorAll("[data-mod]").forEach((b) => b.addEventListener("click", () => { if (state.selectedId) execDsl(`mod ${state.selectedId} ${b.dataset.mod}`, false); }));
$("btnAddCustomMod").onclick = () => { const v = $("inpCustomMod").value.trim(); if (state.selectedId && v) execDsl(`mod ${state.selectedId} ${v}`, false); };
document.querySelectorAll("[data-csg]").forEach((b) => b.addEventListener("click", () => { const tgt = $("csgTargetSelect").value; if (state.selectedId && tgt) execDsl(`bool ${b.dataset.csg} ${state.selectedId} ${tgt}`); }));
$("btnVoxMergeAll")?.addEventListener("click", () => execDsl("vox_merge vox_hero * cell=0.05 ao=0.52 solid=1 greedy=1"));
$("btnVoxMergePbr")?.addEventListener("click", () => execDsl("vox_merge vox_hero * cell=0.05 ao=0.52 solid=1 greedy=1 split=1"));
$("btnVoxSolid")?.addEventListener("click", () => { if (state.selectedId) execDsl(`vox_grid ${state.selectedId} cell=0.05 solid=1`); });
$("btnVoxBevel")?.addEventListener("click", () => { if (state.selectedId) execDsl(`vox_bevel ${state.selectedId} 0.08`); });
$("btnVoxMirror")?.addEventListener("click", () => { if (state.selectedId) execDsl(`vox_mirror ${state.selectedId} x`); });
$("btnVoxCarve")?.addEventListener("click", () => { if (state.selectedId) execDsl(`vox_carve ${state.selectedId} sphere 0.35 @0,0,0`); });

// Material Lab Events
$("btnNewMat").onclick = () => {
  const id = `mat_${state.matCounter++}`;
  execDsl(`mat ${id} #77aaff r=0.4 m=0.3`, false).then(() => { $("texMatSelect").value = id; loadMatEditor(id); switchTab("mat"); });
};
$("texMatSelect").addEventListener("change", (e) => loadMatEditor(e.target.value));
["matRough", "matMetal", "matCC", "matEmInt", "matTransm", "matOutline", "texScale", "texBump"].forEach((id) => {
  $(id)?.addEventListener("input", () => {
    $("valRough").textContent = Number($("matRough").value).toFixed(2);
    $("valMetal").textContent = Number($("matMetal").value).toFixed(2);
    if ($("valCC")) $("valCC").textContent = Number($("matCC").value).toFixed(2);
    $("valEmInt").textContent = Number($("matEmInt").value).toFixed(2);
    if ($("valTransm")) $("valTransm").textContent = Number($("matTransm").value).toFixed(2);
    if ($("valOutline")) $("valOutline").textContent = Number($("matOutline").value).toFixed(3);
    $("valTexScale").textContent = $("texScale").value;
    $("valTexBump").textContent = Number($("texBump").value).toFixed(2);
  });
});
["texKind", "texC1", "texC2", "texScale", "texBump", "texSeed"].forEach((id) => $(id).addEventListener("change", updateTexPreviews));
$("btnApplyMat").onclick = () => {
  const id = $("texMatSelect").value;
  if (!id) return;
  const cc = $("matCC") ? ` cc=${$("matCC").value}` : "";
  const tr = $("matTransm") ? ` tr=${$("matTransm").value}` : "";
  const sh = $("matShade") ? ` shade=${$("matShade").value}` : "";
  const ol = $("matOutline") && Number($("matOutline").value) > 0 ? ` outline=${$("matOutline").value}` : "";
  execDsl(`mat ${id} ${$("matColor").value} r=${$("matRough").value} m=${$("matMetal").value}${cc}${tr}${sh}${ol} e=${$("matEmissive").value} ei=${$("matEmInt").value} tex=${buildTexRecipeFromUI()}`, false);
};

// AAA VFX Studio Events
$("vfxStackSelect").addEventListener("change", (e) => { state.selectedVfx = e.target.value; state.selectedVfxLayer = null; renderVfxUI(); });
$("btnVfxNew").onclick = () => {
  const id = `fx_${state.vfxCounter++}`;
  state.selectedVfx = id;
  execDsl(`vfx ${id} template fireball; mat m_${id} #ff6600 vfx=${id} blend=add; vfx_quad ${id}_mesh 2.0,2.0 @0,1.2,0 m=m_${id}`);
};
$("btnVfxLoadTpl").onclick = () => {
  const tpl = $("vfxTplSelect").value;
  const id = state.selectedVfx || `fx_${tpl}`;
  state.selectedVfx = id;
  execDsl(`vfx ${id} template ${tpl}`);
};
$("btnVfxSpawnAnime")?.addEventListener("click", () => {
  const tpl = $("vfxAnimeTplSelect")?.value || "mach_beam";
  execDsl(`fx_anime ${tpl} ${tpl}_${state.vfxCounter++}`);
});
$("btnVfxBind").onclick = () => {
  if (!state.selectedVfx || !state.selectedId) return;
  const matId = `m_${state.selectedVfx}`;
  execDsl(`vfx ${state.selectedVfx} bind ${matId}; set ${state.selectedId} m=${matId}`);
};
$("vfxStackBlend").addEventListener("change", (e) => { if (state.selectedVfx) execDsl(`vfx ${state.selectedVfx} new blend=${e.target.value}`, false); });
$("vfxStackDur").addEventListener("change", (e) => { if (state.selectedVfx) execDsl(`vfx ${state.selectedVfx} new dur=${e.target.value}`, false); });
$("btnVfxFlipbook").onclick = () => { if (state.selectedVfx) window.open(`/api/vfx/flipbook.png?name=${encodeURIComponent(state.selectedVfx)}&cols=4&rows=4&cell=128`); };
$("btnVfxAddLayer").onclick = () => {
  if (!state.selectedVfx) return;
  const pat = $("vfxNewPat").value;
  const lid = `${pat}_${Math.floor(Math.random() * 900 + 100)}`;
  state.selectedVfxLayer = lid;
  execDsl(`vfx ${state.selectedVfx} add ${lid} ${pat}`);
};
$("btnVfxApplyLayer").onclick = () => {
  if (!state.selectedVfx || !state.selectedVfxLayer) return;
  const c3Val = $("vfxUseC3")?.checked ? $("vfxC3").value : "none";
  const cmd = `vfx ${state.selectedVfx} set ${state.selectedVfxLayer} pattern=${$("vfxPat").value} blend=${$("vfxBlend").value} c1=${$("vfxC1").value} c2=${$("vfxC2").value} c3=${c3Val} polar=${$("vfxPolar").checked ? 1 : 0} tile=${$("vfxTile")?.checked ? 1 : 0} bb=${$("vfxBb")?.checked ? 1 : 0} scale=${$("vfxSu").value},${$("vfxSv").value} pan=${$("vfxPu").value},${$("vfxPv").value} rot=${$("vfxRot").value} warp=${$("vfxWarp").value} curl=${$("vfxCurl")?.value || 0} cel=${$("vfxCel")?.value || 0} con=${$("vfxContrast")?.value || 1} rim=${$("vfxRim")?.value || 0} start=${$("vfxStart").value} dur=${$("vfxDur").value} interval=${$("vfxInterval").value} fi=${$("vfxFi")?.value || 0.12} fo=${$("vfxFo")?.value || 0.25} erode=${$("vfxErode").value} edge=${$("vfxEdge").value} i=${$("vfxInt").value} o=${$("vfxOp").value} seed=${$("vfxSeed").value}`;
  execDsl(cmd, false);
};
$("btnEmApply")?.addEventListener("click", () => {
  if (!state.selectedEmitter) return;
  const cmd = `emitter ${state.selectedEmitter} count=${$("emCount").value} speed=${$("emSpeed").value} drag=${$("emDrag").value} pull=${$("emPull").value} vortex=${$("emVortex").value} turb=${$("emTurb").value} curve=${$("emCurve").value} orient=${$("emOrient").value}`;
  execDsl(cmd, false);
});

// Character Rig & Pose Events
$("btnShowBones").onclick = (e) => { state.showBones = !state.showBones; e.target.classList.toggle("active", state.showBones); };
$("btnOnionSkin")?.addEventListener("click", (e) => { state.onionSkin = !state.onionSkin; e.target.classList.toggle("active", state.onionSkin); });
$("btnShowGizmos").onclick = (e) => { state.showGizmos = !state.showGizmos; e.target.classList.toggle("active", state.showGizmos); };
document.querySelectorAll("[data-add-em]").forEach((b) => {
  b.addEventListener("click", () => {
    const tpl = b.dataset.addEm;
    execDsl(`emitter ${tpl}_${state.vfxCounter++} ${tpl} @0,1.2,0`);
  });
});
$("rigSelect").addEventListener("change", (e) => { state.selectedRig = e.target.value; state.selectedBone = null; renderRigUI(); });
$("btnRigHuman").onclick = () => {
  const rid = `hero_${state.rigCounter++}`;
  state.selectedRig = rid;
  execDsl(`rig ${rid} humanoid h=1.8 @0,0,0`);
};
$("btnRigR15").onclick = () => {
  const rid = `r15_${state.rigCounter++}`;
  state.selectedRig = rid;
  execDsl(`rig ${rid} r15 h=1.8 @0,0,0`);
};
$("btnRigMixamo").onclick = () => {
  const rid = `mixamo_${state.rigCounter++}`;
  state.selectedRig = rid;
  execDsl(`rig ${rid} mixamo h=1.8 @0,0,0`);
};
$("btnRigQuad").onclick = () => {
  const rid = `quad_${state.rigCounter++}`;
  state.selectedRig = rid;
  execDsl(`rig ${rid} quadruped h=1.1 @0,0,0`);
};
$("btnRigMirror")?.addEventListener("click", () => { if (state.selectedRig) execDsl(`pose ${state.selectedRig} mirror l2r`, false); });
$("btnRigReset").onclick = () => { if (state.selectedRig) execDsl(`pose ${state.selectedRig} reset`, false); };
$("btnBindSel").onclick = () => { if (state.selectedRig && state.selectedId) execDsl(`bind ${state.selectedId} ${state.selectedRig}`); };
$("btnBindAll").onclick = () => { if (state.selectedRig) execDsl(`bind all ${state.selectedRig}`); };
$("btnAttachSel").onclick = () => {
  if (state.selectedRig && state.selectedBone && state.selectedId) {
    execDsl(`attach ${state.selectedId} ${state.selectedRig}:${state.selectedBone}`);
  }
};
$("btnRootMotion").onclick = () => { if (state.selectedRig) execDsl(`rig ${state.selectedRig} root_motion`); };
document.querySelectorAll("[data-anim-preset]").forEach((b) => {
  b.addEventListener("click", () => {
    if (!state.selectedRig) return;
    state.playing = true;
    $("tlPlay").textContent = "Pause";
    $("btnPlay").classList.add("active");
    execDsl(`anim_preset ${state.selectedRig} ${b.dataset.animPreset}`);
  });
});
$("chkAutoKey")?.addEventListener("change", (e) => { state.autoKey = e.target.checked; });
["boneRx", "boneRy", "boneRz"].forEach((id) => {
  $(id).addEventListener("input", () => {
    $("valBoneRx").textContent = $("boneRx").value;
    $("valBoneRy").textContent = $("boneRy").value;
    $("valBoneRz").textContent = $("boneRz").value;
    const rig = state.scene?.rigs?.[state.selectedRig];
    const bone = rig?.bones?.find((b) => b.name === state.selectedBone);
    if (bone) bone.rot = [Number($("boneRx").value), Number($("boneRy").value), Number($("boneRz").value)];
  });
  $(id).addEventListener("change", () => {
    if (state.autoKey && state.selectedRig && state.selectedBone) $("btnKeyBone").click();
  });
});
$("btnApplyPose").onclick = () => {
  if (!state.selectedRig || !state.selectedBone) return;
  execDsl(`pose ${state.selectedRig} ${state.selectedBone} r=${$("boneRx").value},${$("boneRy").value},${$("boneRz").value}`, false);
};
$("btnPoseKey").onclick = () => $("btnKeyBone").click();
$("btnSolveIk").onclick = () => {
  if (!state.selectedRig || !state.selectedBone) return;
  execDsl(`ik ${state.selectedRig} ${state.selectedBone} @${$("ikX").value},${$("ikY").value},${$("ikZ").value}`);
};

// Camera & Shortcuts
document.querySelectorAll("[data-cam]").forEach((b) => {
  b.addEventListener("click", () => {
    const m = b.dataset.cam;
    if (m === "persp") { state.cam.yaw = 0.72; state.cam.pitch = 0.45; }
    if (m === "front") { state.cam.yaw = 0; state.cam.pitch = 0.02; }
    if (m === "side")  { state.cam.yaw = Math.PI / 2; state.cam.pitch = 0.02; }
    if (m === "top")   { state.cam.yaw = 0; state.cam.pitch = 1.46; }
  });
});
$("btnFocus").onclick = () => { state.cam.target = [0, 1.0, 0]; state.cam.dist = 5.5; };
$("btnSpin").onclick = (e) => { state.turntable = !state.turntable; e.target.classList.toggle("active", state.turntable); };

window.addEventListener("keydown", (e) => {
  if (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA" || e.target.tagName === "SELECT") return;
  if (!$("uiMakerModal")?.classList.contains("hidden") || !$("presetModal")?.classList.contains("hidden") || !$("renderModal")?.classList.contains("hidden")) return;
  const k = e.key.toLowerCase();
  if (state.modal) {
    if (k === "x" || k === "y" || k === "z") { state.modal.axis = state.modal.axis === k ? null : k; updateModalBanner(); }
    else if (e.key === "Enter") commitModal();
    else if (e.key === "Escape") cancelModal();
    return;
  }
  if (k === "g" && state.selectedId) startModal("G");
  else if (k === "r" && state.selectedId) startModal("R");
  else if (k === "s" && state.selectedId) startModal("S");
  else if ((k === "x" || e.key === "Delete") && state.selectedId) { execDsl(`del ${state.selectedId}`, false); state.selectedId = null; }
  else if (k === " ") { e.preventDefault(); togglePlay(); }
  else if (k === "z" && !e.ctrlKey) {
    state.shadeMode = state.shadeMode === "wire" ? "pbr" : "wire";
    document.querySelectorAll(".btn-seg").forEach((x) => x.classList.toggle("active", x.dataset.shade === state.shadeMode));
  } else if (k === "f") $("btnFocus").click();
  else if (e.ctrlKey && k === "z") { e.preventDefault(); execDsl("undo", false); }
  else if (e.ctrlKey && k === "y") { e.preventDefault(); execDsl("redo", false); }
});

function syncCameraFromScene() {
  const c = state.scene?.camera;
  if (!c) return;
  const dx = c.pos[0] - c.target[0], dy = c.pos[1] - c.target[1], dz = c.pos[2] - c.target[2];
  const dist = Math.hypot(dx, dy, dz) || 5;
  state.cam.target = [...c.target];
  state.cam.dist = dist;
  state.cam.yaw = Math.atan2(dx, dz);
  state.cam.pitch = Math.asin(Math.max(-0.98, Math.min(0.98, dy / dist)));
  state.cam.fov = c.fov || 45;
}

function connectSSE() {
  const ev = new EventSource("/api/events");
  ev.onopen = () => { $("liveBadge").textContent = "LIVE SYNC"; $("liveBadge").classList.remove("off"); };
  ev.onmessage = (msg) => {
    try {
      const d = JSON.parse(msg.data);
      if (d.ai_event && typeof window.onAiActivityEvent === "function") {
        window.onAiActivityEvent(d.ai_event);
      }
      if (d.ai_media && typeof window.onAiMediaEvent === "function") {
        window.onAiMediaEvent(d.ai_media);
      }
      if (d.workspace && typeof window.onWorkspaceUpdate === "function") {
        window.onWorkspaceUpdate(d.workspace);
      }
      if (typeof d.ui_version === "number" && typeof window.refreshActiveUiFromServer === "function") {
        window.refreshActiveUiFromServer(d.ui_version);
      }
      if (typeof d.version === "number") {
        if (d.version <= state.lastVersion) return;
        refreshScene(d.version);
      }
    } catch {
      refreshScene();
    }
  };
  ev.onerror = () => { $("liveBadge").textContent = "OFFLINE"; $("liveBadge").classList.add("off"); };
}

// === Modern Personal-Use Studio Controls ===
// 1. Quick-Create Primitive Grid
document.querySelectorAll("[data-qadd]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const kind = btn.dataset.qadd;
    const sel = $("addPrimSelect");
    if (sel) { sel.value = kind; sel.dispatchEvent(new Event("change")); }
  });
});

// 2. Outliner Live Search Filter
$("outlinerFilter")?.addEventListener("input", (e) => {
  const q = e.target.value.trim().toLowerCase();
  document.querySelectorAll("#outlinerList .list-item").forEach((el) => {
    el.style.display = !q || el.textContent.toLowerCase().includes(q) ? "" : "none";
  });
});

// 3. Collapsible Micro-DSL Console Toggle
$("btnToggleConsole")?.addEventListener("click", () => {
  $("consoleDock")?.classList.toggle("collapsed");
});

// 4. Sculpt Brush Cursor Toggle (click directly on mesh in 3D viewport!)
document.querySelectorAll("[data-brush]").forEach((btn) => {
  btn.addEventListener("click", () => {
    const mode = btn.dataset.brush;
    state.activeSculptBrush = state.activeSculptBrush === mode ? null : mode;
    document.querySelectorAll("[data-brush]").forEach((b) => b.classList.toggle("btn-accent", b.dataset.brush === state.activeSculptBrush));
    if ($("dslLog")) {
      $("dslLog").textContent = state.activeSculptBrush
        ? `Sculpt brush [${state.activeSculptBrush}] active: click on any 3D mesh surface in the viewport.`
        : "Sculpt brush off (normal selection mode).";
    }
  });
});

// 5. Interactive 8x8 Pixel-Art Texture Painter (generates live px: GL_NEAREST texture!)
const pxPalColors = ["#07060d", "#dce0f8", "#8482b2", "#545082", "!#24f4ff", "#8a4c82", "#e03030", "#f5c542"];
let pxActiveIdx = 4;
let pxCells = Array.from({ length: 64 }, (_, i) => {
  const x = i % 8, y = Math.floor(i / 8);
  return (x === 0 || x === 7 || y === 0 || y === 7) ? 0 : 2;
});
let pxDrawing = false;
window.addEventListener("mouseup", () => { pxDrawing = false; });

function renderPxPainter() {
  const palEl = $("pxPalette");
  const gridEl = $("pxGrid");
  if (!palEl || !gridEl) return;
  palEl.innerHTML = "";
  pxPalColors.forEach((c, idx) => {
    const sw = document.createElement("div");
    sw.className = "px-sw" + (idx === pxActiveIdx ? " active" : "");
    sw.style.background = c.replace(/^!/, "");
    sw.title = c.startsWith("!") ? `${c} (Emissive Glow)` : c;
    sw.onclick = () => { pxActiveIdx = idx; renderPxPainter(); };
    palEl.appendChild(sw);
  });
  gridEl.innerHTML = "";
  pxCells.forEach((ci, idx) => {
    const cell = document.createElement("div");
    cell.className = "px-cell";
    cell.style.background = pxPalColors[ci].replace(/^!/, "");
    const paint = () => { pxCells[idx] = pxActiveIdx; cell.style.background = pxPalColors[pxActiveIdx].replace(/^!/, ""); };
    cell.onmousedown = () => { pxDrawing = true; paint(); };
    cell.onmouseenter = () => { if (pxDrawing) paint(); };
    gridEl.appendChild(cell);
  });
}
renderPxPainter();
$("btnClearPx")?.addEventListener("click", () => {
  pxCells = pxCells.map((_, i) => ((i % 8 === 0 || i % 8 === 7 || Math.floor(i / 8) === 0 || Math.floor(i / 8) === 7) ? 0 : 2));
  renderPxPainter();
});
$("btnApplyPx")?.addEventListener("click", () => {
  const id = $("texMatSelect")?.value;
  if (!id) return;
  const rows = [];
  for (let y = 0; y < 8; y++) rows.push(pxCells.slice(y * 8, y * 8 + 8).join(""));
  const recipe = `px:${pxPalColors.join(",")}|${rows.join("/")}`;
  execDsl(`mat ${id} shade=unlit bloom=0 tex=${recipe}`, false);
});

// 6. Visual 3D Thumbnail Preset Gallery Modal + Live Search
let presetThumbsLoaded = false;
$("btnOpenGallery")?.addEventListener("click", () => {
  $("presetModal")?.classList.remove("hidden");
  if (!presetThumbsLoaded) {
    presetThumbsLoaded = true;
    document.querySelectorAll("#presetCardsGrid img[data-src]").forEach((im) => { im.src = im.dataset.src; });
  }
  $("presetSearch")?.focus();
});
$("presetSearch")?.addEventListener("input", (e) => {
  const q = e.target.value.trim().toLowerCase();
  document.querySelectorAll("#presetCardsGrid .preset-card").forEach((c) => {
    c.style.display = !q || c.textContent.toLowerCase().includes(q) ? "" : "none";
  });
});
$("btnCloseGallery")?.addEventListener("click", () => $("presetModal")?.classList.add("hidden"));
$("presetModal")?.addEventListener("click", (e) => { if (e.target.id === "presetModal") $("presetModal").classList.add("hidden"); });

// 7. Live In-App HD Render Studio Modal
let lastRenderObjUrl = null;
async function runInAppRender(pt) {
  const status = $("renderStatus");
  const img = $("renderModalImg");
  const dl = $("btnRenderDownload");
  if (!status || !img) return;
  status.textContent = pt ? "Path Tracing 720p (24 spp, BVH + Denoiser)..." : "Rendering Fast GGX + Clearcoat (720p)...";
  const t0 = performance.now();
  const url = pt ? `/api/pathtrace.png?res=720&samples=24&_=${Date.now()}` : `/api/render.png?res=720&_=${Date.now()}`;
  try {
    const resp = await fetch(url);
    const blob = await resp.blob();
    if (lastRenderObjUrl) URL.revokeObjectURL(lastRenderObjUrl);
    const objUrl = URL.createObjectURL(blob);
    lastRenderObjUrl = objUrl;
    img.src = objUrl;
    img.classList.remove("hidden");
    if (dl) dl.href = objUrl;
    status.textContent = `Rendered in ${((performance.now() - t0) / 1000).toFixed(2)}s (${(blob.size / 1024).toFixed(1)} KB)`;
  } catch (err) {
    status.textContent = `Render failed: ${err}`;
  }
}
$("btnOpenRender")?.addEventListener("click", () => { $("renderModal")?.classList.remove("hidden"); runInAppRender(false); });
$("btnCloseRender")?.addEventListener("click", () => $("renderModal")?.classList.add("hidden"));
$("renderModal")?.addEventListener("click", (e) => { if (e.target.id === "renderModal") $("renderModal").classList.add("hidden"); });
$("btnRenderFastGo")?.addEventListener("click", () => runInAppRender(false));
$("btnRenderPtGo")?.addEventListener("click", () => runInAppRender(true));

fetch("/api/presets").then((r) => r.json()).then((list) => {
  const sel = $("presetSelect");
  const grid = $("presetCardsGrid");
  for (const p of list) {
    const opt = document.createElement("option");
    opt.value = p.name;
    opt.textContent = `${p.name} — ${p.desc.slice(0, 32)}`;
    sel.appendChild(opt);
    if (grid) {
      const card = document.createElement("div");
      card.className = "preset-card";
      card.innerHTML = `<img class="pc-thumb" data-src="/api/icon.png?preset=${encodeURIComponent(p.name)}&res=128" alt="${escHtml(p.name)}" loading="lazy" /><div class="pc-name">${escHtml(p.name)}</div><div class="pc-desc">${escHtml(p.desc)}</div>`;
      card.onclick = () => {
        $("presetModal")?.classList.add("hidden");
        execDsl(`preset ${p.name}`).then(() => syncCameraFromScene());
      };
      grid.appendChild(card);
    }
  }
});
refreshScene().then(() => { $("dslInput").value = state.dsl; syncCameraFromScene(); });
connectSSE();

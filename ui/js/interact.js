// MeshForge Studio — 3D Picking, Modal Transforms & DSL Sync
function projectToScreen(vp, rect, p) {
  const x = vp[0]*p[0] + vp[4]*p[1] + vp[8]*p[2] + vp[12];
  const y = vp[1]*p[0] + vp[5]*p[1] + vp[9]*p[2] + vp[13];
  const w = vp[3]*p[0] + vp[7]*p[1] + vp[11]*p[2] + vp[15];
  if (w <= 1e-4) return null;
  return [rect.left + ((x / w) * 0.5 + 0.5) * rect.width, rect.top + (0.5 - (y / w) * 0.5) * rect.height];
}

function tryPickBone(clientX, clientY, rect) {
  if (!state.showBones || !state.lastRigPoses || !state.lastVP) return false;
  let best = null, bestD = 14;
  for (const [rid, rig] of Object.entries(state.scene?.rigs || {})) {
    const rp = state.lastRigPoses.get(rid);
    if (!rp) continue;
    for (let i = 0; i < rig.bones.length; i++) {
      const b = rig.bones[i], wm = rp.worldPose[i];
      if (!wm) continue;
      const hPt = transformPoint(wm, 0, 0, 0);
      const tPt = transformPoint(wm, b.tail[0] - b.head[0], b.tail[1] - b.head[1], b.tail[2] - b.head[2]);
      const p0 = projectToScreen(state.lastVP, rect, hPt);
      const p1 = projectToScreen(state.lastVP, rect, tPt);
      if (!p0 || !p1) continue;
      const vx = p1[0] - p0[0], vy = p1[1] - p0[1];
      const len2 = vx * vx + vy * vy || 1;
      const u = Math.max(0, Math.min(1, ((clientX - p0[0]) * vx + (clientY - p0[1]) * vy) / len2));
      const d = Math.hypot(clientX - (p0[0] + vx * u), clientY - (p0[1] + vy * u));
      if (d < bestD) { bestD = d; best = { rid, bname: b.name }; }
    }
  }
  if (!best) return false;
  state.selectedRig = best.rid;
  state.selectedBone = best.bname;
  renderRigUI();
  switchTab("rig");
  return true;
}

function rayTri(orig, dir, v0, v1, v2) {
  const e1x = v1[0]-v0[0], e1y = v1[1]-v0[1], e1z = v1[2]-v0[2];
  const e2x = v2[0]-v0[0], e2y = v2[1]-v0[1], e2z = v2[2]-v0[2];
  const hx = dir[1]*e2z - dir[2]*e2y, hy = dir[2]*e2x - dir[0]*e2z, hz = dir[0]*e2y - dir[1]*e2x;
  const a = e1x*hx + e1y*hy + e1z*hz;
  if (Math.abs(a) < 1e-6) return null;
  const f = 1 / a;
  const sx = orig[0]-v0[0], sy = orig[1]-v0[1], sz = orig[2]-v0[2];
  const u = f * (sx*hx + sy*hy + sz*hz);
  if (u < 0 || u > 1) return null;
  const qx = sy*e1z - sz*e1y, qy = sz*e1x - sx*e1z, qz = sx*e1y - sy*e1x;
  const v = f * (dir[0]*qx + dir[1]*qy + dir[2]*qz);
  if (v < 0 || u + v > 1) return null;
  const t = f * (e2x*qx + e2y*qy + e2z*qz);
  return t > 1e-4 ? t : null;
}

function exactMeshHit(m, lOrig, lDir) {
  if (!m.rawPos || !m.rawIdx || m.rawIdx.length > 60000) return null;
  const p = m.rawPos, idx = m.rawIdx;
  let best = null;
  for (let i = 0; i < idx.length; i += 3) {
    const i0 = idx[i]*3, i1 = idx[i+1]*3, i2 = idx[i+2]*3;
    const t = rayTri(lOrig, lDir, [p[i0], p[i0+1], p[i0+2]], [p[i1], p[i1+1], p[i1+2]], [p[i2], p[i2+1], p[i2+2]]);
    if (t !== null && (best === null || t < best)) best = t;
  }
  return best;
}

// --- 3D Ray Picking (bones + live animated/modal meshes + exact triangle cursor sculpting!) ---
function pickAt(clientX, clientY) {
  if (!state.lastVP) return;
  const invVP = invertMat4(state.lastVP);
  if (!invVP) return;
  const rect = canvas.getBoundingClientRect();
  if (!state.activeSculptBrush && tryPickBone(clientX, clientY, rect)) return;
  const nx = ((clientX - rect.left) / rect.width) * 2 - 1;
  const ny = 1 - ((clientY - rect.top) / rect.height) * 2;
  const unproj = (z) => {
    const x = invVP[0]*nx + invVP[4]*ny + invVP[8]*z + invVP[12];
    const y = invVP[1]*nx + invVP[5]*ny + invVP[9]*z + invVP[13];
    const zz = invVP[2]*nx + invVP[6]*ny + invVP[10]*z + invVP[14];
    const w = invVP[3]*nx + invVP[7]*ny + invVP[11]*z + invVP[15];
    return [x / w, y / w, zz / w];
  };
  const pNear = unproj(-1), pFar = unproj(1);
  let dx = pFar[0] - pNear[0], dy = pFar[1] - pNear[1], dz = pFar[2] - pNear[2];
  const l = Math.hypot(dx, dy, dz) || 1;
  const dir = [dx / l, dy / l, dz / l];
  let bestId = null, bestT = 1e9;
  for (const m of state.meshes) {
    let t = null;
    const invM = m.lastModelMat ? invertMat4(m.lastModelMat) : null;
    if (invM && m.localMin && m.localMax) {
      const lOrig = transformPoint(invM, pNear[0], pNear[1], pNear[2]);
      const lEnd = transformPoint(invM, pNear[0] + dir[0], pNear[1] + dir[1], pNear[2] + dir[2]);
      const lDir = [lEnd[0] - lOrig[0], lEnd[1] - lOrig[1], lEnd[2] - lOrig[2]];
      const boxT = rayAABB(lOrig, lDir, m.localMin, m.localMax);
      if (boxT !== null) {
        t = state.activeSculptBrush ? (exactMeshHit(m, lOrig, lDir) ?? boxT) : boxT;
      }
    } else {
      t = rayAABB(pNear, dir, m.aabbMin, m.aabbMax);
    }
    if (t !== null && t < bestT) { bestT = t; bestId = m.id; }
  }
  if (state.activeSculptBrush && bestId && bestT < 1e8) {
    const hit = [pNear[0] + dir[0] * bestT, pNear[1] + dir[1] * bestT, pNear[2] + dir[2] * bestT];
    state.selectedId = bestId;
    const sym = state.sculptSymX ? " sym=x" : "";
    execDsl(`brush ${bestId} ${state.activeSculptBrush} @${hit.map((v) => v.toFixed(2)).join(",")} r=0.40 s=0.08${sym}`, false);
    return;
  }
  state.selectedId = bestId;
  renderUI();
}

// --- Blender G / R / S Modal Transform ---
function startModal(mode) {
  const obj = state.scene?.objects?.find((o) => o.id === state.selectedId);
  if (!obj) return;
  state.modal = {
    mode, axis: null, startX: lastMouseX, startY: lastMouseY,
    origPos: [...obj.pos], origRot: [...obj.rot], origScale: [...obj.scale],
    curPos: [...obj.pos], curRot: [...obj.rot], curScale: [...obj.scale],
  };
  updateModalBanner();
}
function updateModalBanner() {
  const b = $("modalBanner");
  if (!state.modal) { b.classList.add("hidden"); return; }
  const m = state.modal;
  const label = m.mode === "G" ? "GRAB" : m.mode === "R" ? "ROTATE" : "SCALE";
  const ax = m.axis ? ` [${m.axis.toUpperCase()}]` : " [FREE]";
  const vals = m.mode === "G" ? m.curPos : m.mode === "R" ? m.curRot : m.curScale;
  b.textContent = `${label}${ax} (${vals.map((v) => v.toFixed(2)).join(", ")})  |  Click/Enter: OK · Esc: Cancel`;
  b.classList.remove("hidden");
}
function commitModal() {
  if (!state.modal || !state.selectedId) return;
  const m = state.modal, id = state.selectedId;
  state.modal = null; updateModalBanner();
  const cmd = m.mode === "G"
    ? `move ${id} ${m.curPos.map((v) => v.toFixed(3)).join(",")}`
    : m.mode === "R"
    ? `rot ${id} ${m.curRot.map((v) => v.toFixed(1)).join(",")}`
    : `scale ${id} ${m.curScale.map((v) => v.toFixed(3)).join(",")}`;
  execDsl(cmd, false);
}
function cancelModal() { state.modal = null; updateModalBanner(); }

function hitTestGizmoAxis(clientX, clientY) {
  if (!state.showGizmos || !state.selectedId || !state.gizmoOrigin || !state.lastVP) return null;
  const rect = canvas.getBoundingClientRect();
  const o = state.gizmoOrigin;
  const p0 = projectToScreen(state.lastVP, rect, o);
  if (!p0) return null;
  const L = 0.72;
  const axes = [
    ["x", [o[0] + L, o[1], o[2]]],
    ["y", [o[0], o[1] + L, o[2]]],
    ["z", [o[0], o[1], o[2] + L]],
  ];
  let best = null, bestD = 12;
  for (const [name, tip] of axes) {
    const p1 = projectToScreen(state.lastVP, rect, tip);
    if (!p1) continue;
    const vx = p1[0] - p0[0], vy = p1[1] - p0[1];
    const len2 = vx * vx + vy * vy || 1;
    const u = Math.max(0.08, Math.min(1.05, ((clientX - p0[0]) * vx + (clientY - p0[1]) * vy) / len2));
    const d = Math.hypot(clientX - (p0[0] + vx * u), clientY - (p0[1] + vy * u));
    if (d < bestD) { bestD = d; best = name; }
  }
  return best;
}

function solveIkAtCursor(clientX, clientY) {
  if (!state.selectedRig || !state.selectedBone || !state.lastVP || !state.lastRigPoses) return false;
  const rig = state.scene?.rigs?.[state.selectedRig];
  const rp = state.lastRigPoses.get(state.selectedRig);
  const bi = rp?.idxMap?.get(state.selectedBone);
  if (!rig || bi == null) return false;
  const b = rig.bones[bi];
  const curTip = transformPoint(rp.worldPose[bi], b.tail[0] - b.head[0], b.tail[1] - b.head[1], b.tail[2] - b.head[2]);
  const invVP = invertMat4(state.lastVP);
  if (!invVP) return false;
  const rect = canvas.getBoundingClientRect();
  const nx = ((clientX - rect.left) / rect.width) * 2 - 1;
  const ny = 1 - ((clientY - rect.top) / rect.height) * 2;
  const unproj = (z) => {
    const x = invVP[0]*nx + invVP[4]*ny + invVP[8]*z + invVP[12];
    const y = invVP[1]*nx + invVP[5]*ny + invVP[9]*z + invVP[13];
    const zz = invVP[2]*nx + invVP[6]*ny + invVP[10]*z + invVP[14];
    const w = invVP[3]*nx + invVP[7]*ny + invVP[11]*z + invVP[15];
    return [x / w, y / w, zz / w];
  };
  const pNear = unproj(-1), pFar = unproj(1);
  let dx = pFar[0] - pNear[0], dy = pFar[1] - pNear[1], dz = pFar[2] - pNear[2];
  const l = Math.hypot(dx, dy, dz) || 1;
  const dir = [dx / l, dy / l, dz / l];
  const camF = [state.cam.target[0] - state.lastEye[0], state.cam.target[1] - state.lastEye[1], state.cam.target[2] - state.lastEye[2]];
  const denom = dir[0]*camF[0] + dir[1]*camF[1] + dir[2]*camF[2];
  if (Math.abs(denom) < 1e-5) return false;
  const t = ((curTip[0]-pNear[0])*camF[0] + (curTip[1]-pNear[1])*camF[1] + (curTip[2]-pNear[2])*camF[2]) / denom;
  if (t <= 0) return false;
  const pt = [pNear[0] + dir[0]*t, pNear[1] + dir[1]*t, pNear[2] + dir[2]*t];
  if ($("ikX")) { $("ikX").value = pt[0].toFixed(2); $("ikY").value = pt[1].toFixed(2); $("ikZ").value = pt[2].toFixed(2); }
  execDsl(`ik ${state.selectedRig} ${state.selectedBone} @${pt.map((v) => v.toFixed(2)).join(",")}`, false);
  return true;
}

// --- Mouse & Camera Controls ---
let dragMode = null, prevX = 0, prevY = 0, downX = 0, downY = 0, lastMouseX = 0, lastMouseY = 0;
canvas.addEventListener("contextmenu", (e) => e.preventDefault());
canvas.addEventListener("mousedown", (e) => {
  if (state.modal) { if (e.button === 0) commitModal(); else cancelModal(); return; }
  downX = prevX = lastMouseX = e.clientX; downY = prevY = lastMouseY = e.clientY;
  if (e.button === 0 && e.altKey && solveIkAtCursor(e.clientX, e.clientY)) return;
  if (e.button === 0 && !e.shiftKey) {
    const hitAxis = hitTestGizmoAxis(e.clientX, e.clientY);
    if (hitAxis) {
      startModal("G");
      if (state.modal) { state.modal.axis = hitAxis; state.gizmoDrag = true; updateModalBanner(); }
      return;
    }
  }
  dragMode = (e.button === 2 || e.button === 1 || e.shiftKey) ? "pan" : "orbit";
});
window.addEventListener("mouseup", (e) => {
  if (state.gizmoDrag) { state.gizmoDrag = false; commitModal(); return; }
  if (dragMode && Math.hypot(e.clientX - downX, e.clientY - downY) < 4 && e.button === 0) pickAt(e.clientX, e.clientY);
  dragMode = null;
});

// --- Drag & Drop Import (.glb, .obj, .mforge, .json UI Spec) ---
canvas.addEventListener("dragover", (e) => { e.preventDefault(); e.dataTransfer.dropEffect = "copy"; });
canvas.addEventListener("drop", async (e) => {
  e.preventDefault();
  const f = e.dataTransfer?.files?.[0];
  if (!f) return;
  const low = f.name.toLowerCase();
  if (low.endsWith(".mforge") || low.endsWith(".dsl") || low.endsWith(".txt")) {
    const txt = await f.text();
    await execDsl(txt);
    syncCameraFromScene();
  } else if (low.endsWith(".json")) {
    try {
      const spec = JSON.parse(await f.text());
      if (spec && (Array.isArray(spec.cards) || Array.isArray(spec.layers))) {
        await openUiMaker();
        uiMakerState.spec = spec;
        uiMakerState.selectedIdx = 0;
        renderUiMakerAll();
      }
    } catch (_) {}
  } else if (low.endsWith(".glb") || low.endsWith(".obj")) {
    const buf = await f.arrayBuffer();
    const res = await fetch(`/api/import?name=${encodeURIComponent(f.name)}`, { method: "POST", body: buf });
    const j = await res.json();
    if (j.ok) {
      state.selectedId = j.id;
      if ($("dslLog")) $("dslLog").textContent = `Imported ${f.name} -> '${j.id}' (${j.verts} verts, ${j.tris} tris)`;
      await refreshScene(j.version);
    } else if ($("dslLog")) {
      $("dslLog").textContent = `Import error: ${j.error}`;
    }
  }
});
window.addEventListener("mousemove", (e) => {
  lastMouseX = e.clientX; lastMouseY = e.clientY;
  if (state.modal) {
    const m = state.modal;
    const dx = (e.clientX - m.startX) * 0.012, dy = -(e.clientY - m.startY) * 0.012;
    if (m.mode === "G") {
      m.curPos = [...m.origPos];
      if (m.axis === "x") m.curPos[0] += dx;
      else if (m.axis === "y") m.curPos[1] += dy;
      else if (m.axis === "z") m.curPos[2] += dx;
      else { m.curPos[0] += dx * Math.cos(state.cam.yaw); m.curPos[2] -= dx * Math.sin(state.cam.yaw); m.curPos[1] += dy; }
    } else if (m.mode === "R") {
      const deg = (e.clientX - m.startX) * 0.6;
      m.curRot = [...m.origRot];
      if (m.axis === "x") m.curRot[0] += deg; else if (m.axis === "z") m.curRot[2] += deg; else m.curRot[1] += deg;
    } else if (m.mode === "S") {
      const f = Math.max(0.05, 1 + dx * 0.8);
      m.curScale = [...m.origScale];
      if (m.axis === "x") m.curScale[0] *= f; else if (m.axis === "y") m.curScale[1] *= f; else if (m.axis === "z") m.curScale[2] *= f;
      else { m.curScale[0] *= f; m.curScale[1] *= f; m.curScale[2] *= f; }
    }
    updateModalBanner(); return;
  }
  if (!dragMode) return;
  const dx = e.clientX - prevX, dy = e.clientY - prevY;
  prevX = e.clientX; prevY = e.clientY;
  if (dragMode === "orbit") {
    state.cam.yaw -= dx * 0.008;
    state.cam.pitch = Math.max(-1.48, Math.min(1.48, state.cam.pitch + dy * 0.008));
  } else {
    const sp = state.cam.dist * 0.0018;
    const rx = Math.cos(state.cam.yaw), rz = -Math.sin(state.cam.yaw);
    state.cam.target[0] -= dx * rx * sp; state.cam.target[2] -= dx * rz * sp; state.cam.target[1] += dy * sp;
  }
});
canvas.addEventListener("wheel", (e) => {
  e.preventDefault();
  state.cam.dist = Math.max(0.8, Math.min(50, state.cam.dist * (1 + Math.sign(e.deltaY) * 0.1)));
}, { passive: false });

// --- API & UI Sync (deduped against SSE + AbortController race guard) ---
let refreshCtrl = null;
async function execDsl(dsl, logIt = true) {
  const res = await fetch("/api/exec", { method: "POST", body: dsl });
  const rep = await res.json();
  if (logIt) {
    $("dslLog").textContent = rep.errors?.length
      ? `Errors:\n${rep.errors.join("\n")}\n\n${rep.summary}`
      : `OK (${rep.executed} ops)\n${rep.summary}`;
  }
  await refreshScene(rep.version);
  return rep;
}

async function refreshScene(expectedVer = null) {
  if (expectedVer !== null && expectedVer <= state.lastVersion) return;
  if (refreshCtrl) refreshCtrl.abort();
  refreshCtrl = new AbortController();
  const { signal } = refreshCtrl;
  try {
    const [stRes, binRes] = await Promise.all([
      fetch("/api/state", { signal }),
      fetch("/api/meshes.bin", { signal }),
    ]);
    const data = await stRes.json();
    const bin = await binRes.arrayBuffer();
    if (signal.aborted) return;
    state.scene = data.state;
    state.lastVersion = data.state?.version ?? state.lastVersion;
    state.dsl = data.dsl;
    try { if (data.dsl) localStorage.setItem("meshforge_autosave", data.dsl); } catch (_) {}
    state.summary = data.summary;
    state.spec = data.spec;
    uploadBinaryMeshes(bin);
    renderUI();
  } catch (err) {
    if (err?.name !== "AbortError") console.error("refreshScene failed:", err);
  }
}


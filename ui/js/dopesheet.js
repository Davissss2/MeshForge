// MeshForge Studio — Mini Graph Editor (X/Y/Z Curves), Clip Blend & Local Library

let graphOpen = false;

function drawAnimGraph() {
  const cv = $("graphCanvas");
  if (!cv || !graphOpen) return;
  const s = state.scene;
  const tl = s?.timeline;
  const clip = s?.clips?.[tl?.active_clip];
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(240, cv.clientWidth || 600);
  const h = 84;
  if (cv.width !== w * dpr || cv.height !== h * dpr) {
    cv.width = w * dpr;
    cv.height = h * dpr;
  }
  const ctx = cv.getContext("2d");
  ctx.save();
  ctx.scale(dpr, dpr);
  ctx.fillStyle = "#080b12";
  ctx.fillRect(0, 0, w, h);

  // Midline
  ctx.strokeStyle = "#1c2434";
  ctx.lineWidth = 1;
  ctx.beginPath();
  ctx.moveTo(0, h / 2);
  ctx.lineTo(w, h / 2);
  ctx.stroke();

  const dur = Math.max(0.1, tl?.duration || 2.4);
  let target = null, prop = "rot";
  if (state.selectedRig && state.selectedBone) {
    target = `${state.selectedRig}:${state.selectedBone}`;
    prop = "rot";
  } else if (state.selectedId) {
    target = state.selectedId;
    prop = clip?.tracks?.find((tr) => tr.target === target)?.prop || "pos";
  } else if (clip?.tracks?.length) {
    target = clip.tracks[0].target;
    prop = clip.tracks[0].prop;
  }

  if (clip && target) {
    const N = 120;
    const pts = [];
    let minV = -1, maxV = 1;
    for (let i = 0; i <= N; i++) {
      const t = (i / N) * dur;
      const v = sampleClipTarget(clip, target, prop, t) || [0, 0, 0];
      pts.push(v);
      for (let a = 0; a < 3; a++) {
        if (v[a] < minV) minV = v[a];
        if (v[a] > maxV) maxV = v[a];
      }
    }
    const span = Math.max(0.01, maxV - minV);
    const mapY = (val) => h - 8 - ((val - minV) / span) * (h - 16);
    const cols = ["#f43f5e", "#22c55e", "#38bdf8"];
    for (let a = 0; a < 3; a++) {
      ctx.strokeStyle = cols[a];
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      for (let i = 0; i <= N; i++) {
        const x = (i / N) * w;
        const y = mapY(pts[i][a]);
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    }
    ctx.fillStyle = "#94a3b8";
    ctx.font = "10px monospace";
    ctx.fillText(`${target} (${prop})  [X:red Y:grn Z:blu]  range ${minV.toFixed(1)}..${maxV.toFixed(1)}`, 8, 12);
  } else {
    ctx.fillStyle = "#64748b";
    ctx.font = "11px monospace";
    ctx.fillText("Select a bone or animated object to inspect X/Y/Z curves.", 10, 44);
  }

  // Playhead
  const px = Math.max(1, Math.min(w - 1, (state.animTime / dur) * w));
  ctx.strokeStyle = "#facc15";
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(px, 0);
  ctx.lineTo(px, h);
  ctx.stroke();
  ctx.restore();
}

setInterval(() => { if (graphOpen) drawAnimGraph(); }, 50);

$("btnGraphToggle")?.addEventListener("click", (e) => {
  graphOpen = !graphOpen;
  e.target.classList.toggle("active", graphOpen);
  $("graphWrap")?.classList.toggle("hidden", !graphOpen);
  if (graphOpen) drawAnimGraph();
});

$("btnClipBlend")?.addEventListener("click", () => {
  const keys = Object.keys(state.scene?.clips || {});
  if (keys.length < 2) {
    if ($("dslLog")) $("dslLog").textContent = "Need at least 2 animation clips to blend (e.g. load Walk + Slash presets first).";
    return;
  }
  const def = `${keys[0]} ${keys[1]} upper_body`;
  const ans = window.prompt("Blend clips: <base> <overlay> [mask=upper_body|lower_body|all]", def);
  if (!ans || !ans.trim()) return;
  const [b, o, m] = ans.trim().split(/\s+/);
  if (!b || !o) return;
  execDsl(`clip_blend ${b}_${o} ${b} ${o} mask=${m || "upper_body"} w=1.0`);
});

$("btnShadows")?.addEventListener("click", (e) => {
  state.shadowsEnabled = !state.shadowsEnabled;
  e.target.classList.toggle("active", state.shadowsEnabled);
});

$("btnCamAuto")?.addEventListener("click", async () => {
  await execDsl("cam auto hero", false);
  syncCameraFromScene();
});

$("btnQuickForge")?.addEventListener("click", async () => {
  const ans = window.prompt("Forge parametric asset: <sword|gun|shield|tower|tree> [seed] [style=fantasy|cyber|gold_royal|dark_souls|scifi|pastel]", `sword ${Math.floor(Math.random() * 900 + 10)} cyber`);
  if (!ans || !ans.trim()) return;
  const [kind, seed, style] = ans.trim().split(/\s+/);
  await execDsl(`forge ${kind || "sword"} seed=${seed || 42} style=${style || "fantasy"}`);
  syncCameraFromScene();
});

$("btnCopyAiPrompt")?.addEventListener("click", () => {
  const prompt = [
    "You are a 3D technical artist using MeshForge Micro-DSL.",
    "Return ONLY valid MeshForge Micro-DSL commands (use `palette`, `rbox`/`rcyl`/`sdf`/`loft`, `snap`, `mirror_obj`, `ring_array`, `ground all`, and end with `cam auto hero`).",
    "",
    state.spec || "",
    "",
    "Current scene summary:",
    state.summary || "(empty)",
    "",
    "Task: <describe the 3D model, animation, or Game UI you want>",
  ].join("\n");
  navigator.clipboard?.writeText(prompt);
  if ($("dslLog")) $("dslLog").textContent = "Copied full AI Prompt (Spec + Scene Summary) to clipboard! Paste into any LLM.";
});

$("chkSculptSymX")?.addEventListener("change", (e) => {
  state.sculptSymX = e.target.checked;
});

// Local Prefab Library (./library/) + Studio Autosave
$("btnLibSave")?.addEventListener("click", async () => {
  const name = window.prompt("Save current 3D scene to local library (.mforge):", "my_asset.mforge");
  if (!name || !name.trim()) return;
  const fname = name.trim().endsWith(".mforge") ? name.trim() : `${name.trim()}.mforge`;
  const res = await fetch(`/api/library?name=${encodeURIComponent(fname)}`, { method: "POST", body: state.dsl || "" });
  const j = await res.json();
  if ($("dslLog")) $("dslLog").textContent = j.ok ? `Saved to library/${j.name} (${j.bytes} bytes)` : `Library save error: ${j.error}`;
});

$("btnLibLoad")?.addEventListener("click", async () => {
  const res = await fetch("/api/library");
  if (!res.ok) return;
  const items = await res.json();
  const hasAuto = !!localStorage.getItem("meshforge_autosave");
  const list = hasAuto ? ["[autosave]", ...items] : items;
  if (!list.length) {
    if ($("dslLog")) $("dslLog").textContent = "Library is empty. Click 'Save Lib' to save your first prefab.";
    return;
  }
  const pick = window.prompt(`Load from library/ (${list.join(", ")}):`, list[0]);
  if (!pick || !pick.trim()) return;
  if (pick.trim() === "[autosave]") {
    const saved = localStorage.getItem("meshforge_autosave");
    if (saved) { await execDsl(saved); syncCameraFromScene(); }
    return;
  }
  const r2 = await fetch(`/api/library?name=${encodeURIComponent(pick.trim())}`);
  if (!r2.ok) return;
  const txt = await r2.text();
  if (pick.trim().endsWith(".json")) {
    await openUiMaker();
    uiMakerState.spec = JSON.parse(txt);
    renderUiMakerAll();
  } else {
    await execDsl(txt);
    syncCameraFromScene();
  }
});

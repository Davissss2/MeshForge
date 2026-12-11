// MeshForge Studio — Real-Time AI Live Monitor, Pause Guard,
// Human-in-the-Loop Correction Notes & Snapshot Time-Travel Rollback

(() => {
  const $id = (x) => document.getElementById(x);

  const aiState = {
    activeProject: null,
    activeAsset: null,
    aiPaused: false,
    aiActive: null,
    history: [],
    notes: [],
    followAi: true,
  };
  window.mfWorkspace = aiState;

  function fmtAgo(tsMs) {
    if (!tsMs) return "";
    const s = Math.max(0, Math.floor((Date.now() - tsMs) / 1000));
    if (s < 5) return "ahora";
    if (s < 60) return `hace ${s}s`;
    if (s < 3600) return `hace ${Math.floor(s / 60)}m`;
    return `hace ${Math.floor(s / 3600)}h`;
  }

  function updateSelectedChip() {
    const label = state?.selectedId ? `Pieza: ${state.selectedId}` : "Escena general";
    const c1 = $id("aiSelectedChip");
    const c2 = $id("qnpTargetChip");
    if (c1) c1.textContent = label;
    if (c2) c2.textContent = label;
  }

  // Keep selected chip updated whenever user clicks objects
  const origRenderUI = window.renderUI;
  if (typeof origRenderUI === "function") {
    window.renderUI = function wrappedRenderUI() {
      origRenderUI.apply(this, arguments);
      updateSelectedChip();
    };
  }

  function renderTopbarCrumbs() {
    const pEl = $id("activeProjName");
    const aEl = $id("activeAssetName");
    if (pEl) pEl.textContent = aiState.activeProject ? aiState.activeProject.replace(/_/g, " ") : "Sesion IA";
    if (aEl) aEl.textContent = aiState.activeAsset ? aiState.activeAsset.replace(/\.(mf|mforge|ui\.json)$/i, "") : "En vivo";

    const wsStrip = $id("aiWorkspaceStrip");
    if (wsStrip) {
      const pTxt = aiState.activeProject ? `Proyecto: ${aiState.activeProject}` : "Proyecto: Sin asignar";
      const aTxt = aiState.activeAsset ? aiState.activeAsset : "escena en vivo";
      wsStrip.innerHTML = `<span><strong>${escHtml(pTxt)}</strong></span><span class="muted">${escHtml(aTxt)}</span>`;
    }
  }

  function renderAiUi() {
    renderTopbarCrumbs();
    updateSelectedChip();

    const pendingCount = aiState.notes.filter((n) => n.status === "pending").length;
    const pill = $id("aiLivePill");
    const pillTxt = $id("aiLiveText");
    const badge = $id("aiNotesBadge");
    const banner = $id("vpAiBanner");
    const bannerTxt = $id("vpAiBannerText");
    const pauseBtn = $id("btnAiPauseToggle");
    const vpPauseBtn = $id("btnVpPauseAi");

    if (badge) {
      badge.textContent = String(pendingCount);
      badge.classList.toggle("hidden", pendingCount === 0);
    }

    if (pauseBtn) {
      pauseBtn.textContent = aiState.aiPaused ? "Reanudar IA" : "Pausar IA";
      pauseBtn.classList.toggle("btn-accent", aiState.aiPaused);
    }
    if (vpPauseBtn) {
      vpPauseBtn.textContent = aiState.aiPaused ? "Reanudar IA" : "Pausar IA";
    }

    if (pill && pillTxt) {
      pill.classList.remove("working", "connected", "paused", "error");
      if (aiState.aiPaused) {
        pill.classList.add("paused");
        pillTxt.textContent = "IA Pausada (tu controlas)";
      } else if (aiState.aiActive) {
        pill.classList.add("working");
        pillTxt.textContent = `IA: ${aiState.aiActive.action_label || aiState.aiActive.tool}`;
      } else if (aiState.history.length > 0) {
        const last = aiState.history[0];
        pill.classList.add(last.status === "error" ? "error" : "connected");
        pillTxt.textContent = `IA · ${last.action_label || last.tool}`;
      } else {
        pill.classList.add("connected");
        pillTxt.textContent = "IA en vivo · Lista";
      }
    }

    // Floating viewport live banner when AI is actively running or paused
    if (banner && bannerTxt) {
      if (aiState.aiActive) {
        banner.classList.remove("hidden", "paused");
        const act = aiState.aiActive.action_label || aiState.aiActive.tool;
        bannerTxt.textContent = `IA trabajando: ${act} (${aiState.aiActive.summary})`;
      } else if (aiState.aiPaused) {
        banner.classList.remove("hidden");
        banner.classList.add("paused");
        bannerTxt.textContent = "IA pausada: edita libremente o escribe una correccion";
      } else {
        banner.classList.add("hidden");
      }
    }

    // Active card inside drawer
    const activeCard = $id("aiActiveCard");
    if (activeCard) {
      activeCard.classList.toggle("working", !!aiState.aiActive && !aiState.aiPaused);
      activeCard.classList.toggle("paused", aiState.aiPaused);
      if (aiState.aiPaused) {
        activeCard.innerHTML = `<div class="ai-active-title">IA Pausada por ti</div><div class="ai-active-sub">La IA no modificara la escena hasta que pulses Reanudar. Tus notas de correccion se le enviaran automaticamente.</div>`;
      } else if (aiState.aiActive) {
        activeCard.innerHTML = `<div class="ai-active-title">Trabajando ahora: ${escHtml(aiState.aiActive.action_label || aiState.aiActive.tool)}</div><div class="ai-active-sub">${escHtml(aiState.aiActive.summary)}</div>`;
      } else {
        activeCard.innerHTML = `<div class="ai-active-title">IA en espera · Conectada en vivo</div><div class="ai-active-sub">Cuando tu agente IA cree o edite modelos, VFX o UIs por MCP, veras cada paso aqui en tiempo real.</div>`;
      }
    }

    // Human Correction Notes List
    const nList = $id("aiNotesList");
    if (nList) {
      if (aiState.notes.length === 0) {
        nList.innerHTML = `<div class="muted" style="font-size:10.5px;padding:4px 2px;">Sin notas pendientes. Selecciona una pieza 3D y escribe que quieres cambiar.</div>`;
      } else {
        nList.innerHTML = aiState.notes
          .map(
            (n) => `
          <div class="ai-note-item ${n.status === "resolved" ? "resolved" : ""}">
            <div class="ai-note-top">
              <span class="badge">${escHtml(n.target_obj || "Escena")}</span>
              <div class="ai-note-actions">
                <button class="icon-btn note-act" data-id="${n.id}" data-act="${n.status === "resolved" ? "reopen" : "resolve"}" title="Marcar resuelta">${n.status === "resolved" ? "Reabrir" : "Hecho"}</button>
                <button class="icon-btn note-act" data-id="${n.id}" data-act="delete" title="Borrar">x</button>
              </div>
            </div>
            <div>${escHtml(n.text)}</div>
          </div>`
          )
          .join("");
        nList.querySelectorAll(".note-act").forEach((b) => {
          b.onclick = () => updateNote(Number(b.dataset.id), b.dataset.act);
        });
      }
    }

    // Live AI Activity Timeline with 1-Click Snapshot Rollback
    const list = $id("aiFeedList");
    if (list) {
      if (aiState.history.length === 0) {
        list.innerHTML = `<div class="empty-msg">Todavia no hay actividad de la IA en esta sesion.<br/><br/>Abre tu agente con MeshForge MCP y sus cambios apareceran aqui en vivo.</div>`;
      } else {
        list.innerHTML = aiState.history
          .map(
            (ev) => `
          <div class="ai-ev-item ${ev.status === "error" ? "error" : ""}">
            <div class="ai-ev-top">
              <span class="ai-ev-label">${escHtml(ev.action_label || ev.tool)}</span>
              <span class="ai-ev-meta">${ev.status === "error" ? "ERR" : "OK"} · ${ev.duration_ms}ms · ${fmtAgo(ev.ts_ms)}</span>
            </div>
            <div class="ai-ev-sum">${escHtml(ev.summary)}</div>
            <div class="ai-ev-foot">
              <span class="muted" style="font-size:10px;">${ev.objects_count ? `${ev.objects_count} piezas` : ""}${ev.project ? ` · ${escHtml(ev.project)}` : ""}</span>
              ${ev.step_id ? `<button class="btn-mini btn-soft ai-revert-btn" data-step="${ev.step_id}">Revertir aqui</button>` : ""}
            </div>
            ${ev.detail ? `<div class="ai-ev-det">${escHtml(ev.detail)}</div>` : ""}
          </div>`
          )
          .join("");
        list.querySelectorAll(".ai-revert-btn").forEach((b) => {
          b.onclick = () => restoreStep(Number(b.dataset.step));
        });
      }
    }

    if (typeof window.onStudioProjectsSync === "function") {
      window.onStudioProjectsSync();
    }
  }

  async function toggleAiPause() {
    const next = !aiState.aiPaused;
    const r = await fetch("/api/workspace/ai-pause", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ paused: next }),
    });
    const d = await r.json();
    if (d.ok) {
      aiState.aiPaused = d.ai_paused;
      renderAiUi();
      window.showToast(next ? "IA pausada: puedes editar sin interrupciones" : "IA reanudada", next ? "warn" : "ok");
    }
  }

  async function submitNote(rawText) {
    const text = (rawText || "").trim();
    if (!text) return false;
    const target_obj = state?.selectedId || null;
    const r = await fetch("/api/workspace/note", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ text, target_obj }),
    });
    const d = await r.json();
    if (d.ok) {
      window.showToast("Correccion enviada a la IA", "ok");
      return true;
    }
    return false;
  }

  async function updateNote(id, action) {
    await fetch("/api/workspace/note/update", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id, action }),
    });
  }

  async function restoreStep(stepId) {
    const r = await fetch("/api/workspace/restore", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ step_id: stepId }),
    });
    const d = await r.json();
    if (d.ok) {
      if (typeof refreshScene === "function") await refreshScene(d.version);
      window.showToast("Escena restaurada a ese paso", "ok");
    } else {
      window.showToast("Snapshot no disponible", "warn");
    }
  }

  // SSE Handlers
  window.onAiActivityEvent = (ev) => {
    if (!ev) return;
    if (ev.status === "cleared") {
      aiState.aiActive = null;
      aiState.history = [];
    } else if (ev.status === "running") {
      aiState.aiActive = ev;
      if (aiState.followAi && typeof window.setStudioMode === "function" && window.mfHubMode === "projects") {
        window.setStudioMode("studio");
      }
    } else {
      aiState.aiActive = null;
      aiState.history.unshift(ev);
      if (aiState.history.length > 50) aiState.history.pop();
      if (aiState.followAi && ev.status === "done" && (ev.tool === "scene_preset" || ev.tool === "scene_load")) {
        setTimeout(() => typeof syncCameraFromScene === "function" && syncCameraFromScene(), 180);
      }
    }
    renderAiUi();
  };

  window.onWorkspaceUpdate = (ws) => {
    if (!ws) return;
    aiState.activeProject = ws.active_project || null;
    aiState.activeAsset = ws.active_asset || null;
    aiState.aiPaused = !!ws.ai_paused;
    if (ws.active !== undefined) aiState.aiActive = ws.active;
    if (Array.isArray(ws.history)) aiState.history = ws.history;
    if (Array.isArray(ws.notes)) aiState.notes = ws.notes;
    renderAiUi();
  };

  async function loadInitialWorkspace() {
    try {
      const r = await fetch("/api/workspace");
      const ws = await r.json();
      window.onWorkspaceUpdate(ws);
    } catch {}
  }

  // Bindings
  $id("aiLivePill")?.addEventListener("click", () => $id("aiDrawer")?.classList.toggle("hidden"));
  $id("btnVpOpenAi")?.addEventListener("click", () => $id("aiDrawer")?.classList.remove("hidden"));
  $id("btnCloseAiDrawer")?.addEventListener("click", () => $id("aiDrawer")?.classList.add("hidden"));
  $id("btnAiPauseToggle")?.addEventListener("click", toggleAiPause);
  $id("btnVpPauseAi")?.addEventListener("click", toggleAiPause);
  $id("btnVpUndoAi")?.addEventListener("click", () => execDsl("undo", false));
  $id("btnAiUndo")?.addEventListener("click", () => execDsl("undo", false));
  $id("chkFollowAi")?.addEventListener("change", (e) => { aiState.followAi = e.target.checked; });
  $id("btnAiClearLog")?.addEventListener("click", () => fetch("/api/ai/activity/clear", { method: "POST" }));

  $id("btnAiAddNote")?.addEventListener("click", async () => {
    const inp = $id("aiNoteInput");
    if (await submitNote(inp?.value)) inp.value = "";
  });
  $id("aiNoteInput")?.addEventListener("keydown", async (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      if (await submitNote(e.target.value)) e.target.value = "";
    }
  });

  // Quick Note Popover inside Viewport + Inspector "Ask AI to fix object"
  function openQuickNote() {
    updateSelectedChip();
    $id("quickNotePopover")?.classList.remove("hidden");
    $id("qnpInput")?.focus();
  }
  $id("toolAnnotate")?.addEventListener("click", openQuickNote);
  $id("btnAskAiFixObj")?.addEventListener("click", openQuickNote);
  $id("btnQnpCancel")?.addEventListener("click", () => $id("quickNotePopover")?.classList.add("hidden"));
  $id("btnQnpSend")?.addEventListener("click", async () => {
    const inp = $id("qnpInput");
    if (await submitNote(inp?.value)) {
      inp.value = "";
      $id("quickNotePopover")?.classList.add("hidden");
    }
  });
  $id("qnpInput")?.addEventListener("keydown", async (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      $id("btnQnpSend")?.click();
    }
  });

  $id("btnAiCopyNotes")?.addEventListener("click", () => {
    const pending = aiState.notes.filter((n) => n.status === "pending");
    if (pending.length === 0) {
      window.showToast("No hay notas pendientes para copiar", "warn");
      return;
    }
    const header = `Correcciones en MeshForge (${aiState.activeProject || "escena"} / ${aiState.activeAsset || "en vivo"}):`;
    const body = pending.map((n) => `- ${n.target_obj ? `[${n.target_obj}] ` : ""}${n.text}`).join("\n");
    navigator.clipboard?.writeText(`${header}\n${body}`);
    window.showToast("Correcciones copiadas para pegar en el chat", "ok");
  });

  $id("btnAiCopyMcp")?.addEventListener("click", () => {
    const cfg = JSON.stringify({ mcpServers: { meshforge: { command: "meshforge.exe", args: ["mcp"] } } }, null, 2);
    navigator.clipboard?.writeText(cfg);
    window.showToast("Configuracion MCP copiada", "ok");
  });

  loadInitialWorkspace();
  setInterval(() => { if (aiState.history.length > 0) renderAiUi(); }, 15000);
})();

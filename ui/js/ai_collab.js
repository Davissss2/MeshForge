// MeshForge Studio: Real-Time AI Live Monitor & Images/GIFs Media Inbox

(() => {
  const $id = (x) => document.getElementById(x);

  const aiState = {
    activeProject: null,
    activeAsset: null,
    aiActive: null,
    history: [],
    media: [],
    unreadMedia: 0,
    activeTab: "media", // "media" | "activity"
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

  function fmtBytes(n) {
    if (!n) return "";
    if (n < 1024) return `${n} B`;
    if (n < 1048576) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / 1048576).toFixed(2)} MB`;
  }

  function openLightbox(item) {
    const lb = $id("mediaLightbox");
    if (!lb || !item) return;
    if ($id("lbTitle")) $id("lbTitle").textContent = item.title || item.filename || "Vista previa";
    if ($id("lbMessage")) $id("lbMessage").textContent = item.message || "";
    const img = $id("lbImg");
    if (img) img.src = item.url;
    const dl = $id("lbDownload");
    if (dl) {
      dl.href = item.url;
      dl.download = item.filename || "preview.png";
    }
    lb.classList.remove("hidden");
  }
  window.openAiMediaLightbox = openLightbox;

  function setDrawerTab(tab) {
    aiState.activeTab = tab;
    document.querySelectorAll(".ai-dtab").forEach((b) => {
      b.classList.toggle("active", b.dataset.aitab === tab);
    });
    $id("aiPanelMedia")?.classList.toggle("hidden", tab !== "media");
    $id("aiPanelActivity")?.classList.toggle("hidden", tab !== "activity");
    if (tab === "media") {
      aiState.unreadMedia = 0;
      renderBadge();
    }
  }

  function renderBadge() {
    const badge = $id("aiMediaBadge");
    if (!badge) return;
    const cnt = aiState.unreadMedia > 0 ? aiState.unreadMedia : aiState.media.length;
    badge.textContent = String(cnt);
    badge.classList.toggle("hidden", cnt === 0);
  }

  function renderTopbarCrumbs() {
    const pEl = $id("activeProjName");
    const aEl = $id("activeAssetName");
    if (pEl) pEl.textContent = aiState.activeProject ? aiState.activeProject.replace(/_/g, " ") : "Sesion IA";
    if (aEl) aEl.textContent = aiState.activeAsset ? aiState.activeAsset.replace(/\.(mf|mforge|ui\.json)$/i, "") : "En vivo";

    const wsStrip = $id("aiWorkspaceStrip");
    if (wsStrip) {
      const pTxt = aiState.activeProject ? `Proyecto: ${aiState.activeProject}` : "Sesion en vivo";
      const aTxt = aiState.activeAsset ? aiState.activeAsset : "escena actual";
      wsStrip.innerHTML = `<span><strong>${escHtml(pTxt)}</strong></span><span class="muted">${escHtml(aTxt)}</span>`;
    }
  }

  function renderMediaList() {
    const list = $id("aiMediaList");
    if ($id("aiMediaTabCnt")) $id("aiMediaTabCnt").textContent = String(aiState.media.length);
    if (!list) return;
    if (aiState.media.length === 0) {
      list.innerHTML = `<div class="empty-msg"><div class="empty-title">Sin imagenes ni GIFs aun</div><p>Cuando la IA genere un render, un GIF animado o te envie una imagen para revisar, aparecera aqui al instante.</p></div>`;
      return;
    }
    list.innerHTML = "";
    for (const item of aiState.media) {
      const isGif = (item.mime || "").includes("gif") || (item.filename || "").toLowerCase().endsWith(".gif");
      const card = document.createElement("div");
      card.className = "ai-media-card";
      card.innerHTML = `
        <div class="ai-media-top">
          <span class="ai-media-title">${escHtml(item.title || item.filename)}</span>
          <span class="badge">${isGif ? "GIF" : "PNG"}</span>
        </div>
        ${item.message ? `<div class="ai-media-msg">${escHtml(item.message)}</div>` : ""}
        <div class="ai-media-thumb">
          <img src="${escHtml(item.url)}" alt="${escHtml(item.title || "Vista previa")}" loading="lazy" />
        </div>
        <div class="ai-media-foot">
          <span class="muted">${fmtBytes(item.bytes)} · ${fmtAgo(item.ts_ms)}</span>
          <div class="toolbar-group">
            <button class="btn-mini btn-soft ai-med-view">Ver grande</button>
            <a class="btn-mini btn-dl-link" href="${escHtml(item.url)}" download="${escHtml(item.filename || "preview.png")}">Guardar</a>
          </div>
        </div>`;
      card.querySelector(".ai-media-thumb").onclick = () => openLightbox(item);
      card.querySelector(".ai-med-view").onclick = () => openLightbox(item);
      list.appendChild(card);
    }
  }

  function renderAiUi() {
    renderTopbarCrumbs();
    renderBadge();
    renderMediaList();

    if ($id("aiActTabCnt")) $id("aiActTabCnt").textContent = String(aiState.history.length);

    const pill = $id("aiLivePill");
    const pillTxt = $id("aiLiveText");
    const banner = $id("vpAiBanner");
    const bannerTxt = $id("vpAiBannerText");

    if (pill && pillTxt) {
      pill.classList.remove("working", "connected", "error");
      if (aiState.aiActive) {
        pill.classList.add("working");
        pillTxt.textContent = `IA: ${aiState.aiActive.action_label || aiState.aiActive.tool}`;
      } else if (aiState.history.length > 0) {
        const last = aiState.history[0];
        pill.classList.add(last.status === "error" ? "error" : "connected");
        pillTxt.textContent = `IA · ${last.action_label || last.tool}`;
      } else {
        pill.classList.add("connected");
        pillTxt.textContent = "IA en vivo";
      }
    }

    if (banner && bannerTxt) {
      if (aiState.aiActive) {
        banner.classList.remove("hidden");
        const act = aiState.aiActive.action_label || aiState.aiActive.tool;
        bannerTxt.textContent = `IA trabajando: ${act} (${aiState.aiActive.summary})`;
      } else {
        banner.classList.add("hidden");
      }
    }

    const activeCard = $id("aiActiveCard");
    if (activeCard) {
      activeCard.classList.toggle("working", !!aiState.aiActive);
      if (aiState.aiActive) {
        activeCard.innerHTML = `<div class="ai-active-title">Trabajando ahora: ${escHtml(aiState.aiActive.action_label || aiState.aiActive.tool)}</div><div class="ai-active-sub">${escHtml(aiState.aiActive.summary)}</div>`;
      } else {
        activeCard.innerHTML = `<div class="ai-active-title">IA conectada en tiempo real</div><div class="ai-active-sub">Aqui ves lo que construye la IA y las imagenes o GIFs que te envia para revisar.</div>`;
      }
    }

    const list = $id("aiFeedList");
    if (list) {
      if (aiState.history.length === 0) {
        list.innerHTML = `<div class="empty-msg">Todavia no hay actividad de la IA en esta sesion.<br/><br/>Cuando tu agente IA use MeshForge MCP, cada paso aparecera aqui en vivo.</div>`;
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

  window.onAiMediaEvent = (item) => {
    if (!item || !item.id) return;
    aiState.media = [item, ...aiState.media.filter((m) => m.id !== item.id)].slice(0, 24);
    const drawerOpen = !$id("aiDrawer")?.classList.contains("hidden");
    if (!drawerOpen || aiState.activeTab !== "media") {
      aiState.unreadMedia += 1;
    }
    renderAiUi();
    const isGif = (item.mime || "").includes("gif");
    window.showToast(`La IA te envio un ${isGif ? "GIF" : "render"}: ${item.message || item.title}`, "ok");
  };

  window.onWorkspaceUpdate = (ws) => {
    if (!ws) return;
    aiState.activeProject = ws.active_project || null;
    aiState.activeAsset = ws.active_asset || null;
    if (ws.active !== undefined) aiState.aiActive = ws.active;
    if (Array.isArray(ws.history)) aiState.history = ws.history;
    if (Array.isArray(ws.media)) aiState.media = ws.media;
    renderAiUi();
  };

  async function loadInitialWorkspace() {
    try {
      const ws = await (await fetch("/api/workspace")).json();
      window.onWorkspaceUpdate(ws);
    } catch {}
  }

  // Bindings
  $id("aiLivePill")?.addEventListener("click", () => {
    const dr = $id("aiDrawer");
    if (!dr) return;
    dr.classList.toggle("hidden");
    if (!dr.classList.contains("hidden") && aiState.activeTab === "media") {
      aiState.unreadMedia = 0;
      renderBadge();
    }
  });
  $id("btnVpOpenAi")?.addEventListener("click", () => $id("aiDrawer")?.classList.remove("hidden"));
  $id("btnCloseAiDrawer")?.addEventListener("click", () => $id("aiDrawer")?.classList.add("hidden"));
  document.querySelectorAll(".ai-dtab").forEach((b) => {
    b.addEventListener("click", () => setDrawerTab(b.dataset.aitab));
  });
  $id("btnCloseLightbox")?.addEventListener("click", () => $id("mediaLightbox")?.classList.add("hidden"));
  $id("mediaLightbox")?.addEventListener("click", (e) => {
    if (e.target.id === "mediaLightbox") $id("mediaLightbox").classList.add("hidden");
  });

  $id("btnAiCaptureNow")?.addEventListener("click", async () => {
    const btn = $id("btnAiCaptureNow");
    btn.textContent = "Capturando...";
    try {
      await fetch("/api/ai/media", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ title: "Captura actual", message: "Vista rapida de la escena", capture: "png" }),
      });
    } finally {
      btn.textContent = "Capturar escena";
    }
  });
  $id("btnAiClearMedia")?.addEventListener("click", () => fetch("/api/ai/media/clear", { method: "POST" }));
  $id("chkFollowAi")?.addEventListener("change", (e) => { aiState.followAi = e.target.checked; });
  $id("btnAiUndo")?.addEventListener("click", () => execDsl("undo", false));
  $id("btnAiClearLog")?.addEventListener("click", () => fetch("/api/ai/activity/clear", { method: "POST" }));
  $id("btnAiCopyMcp")?.addEventListener("click", () => {
    const cfg = JSON.stringify({ mcpServers: { meshforge: { command: "meshforge.exe", args: ["mcp"] } } }, null, 2);
    navigator.clipboard?.writeText(cfg);
    window.showToast("Configuracion MCP copiada", "ok");
  });

  loadInitialWorkspace();
  setInterval(() => { if (aiState.history.length > 0 || aiState.media.length > 0) renderAiUi(); }, 15000);
})();

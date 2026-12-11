// MeshForge Studio Hub: Projects Home Menu (Default Screen), Featured AI Live Project,
// All-in-One Project Creators (3D, VFX, Anim, UI, Voxel, Full), Asset Board & Presets

(() => {
  const KIND_META = {
    all: { label: "Todo en Uno", starter: "model", mode: "studio", tab: "obj" },
    model: { label: "Modelo 3D", starter: "model", mode: "studio", tab: "obj" },
    vfx: { label: "Efectos VFX", starter: "vfx", mode: "vfx", tab: "vfx" },
    anim: { label: "Animacion y Rig", starter: "anim", mode: "studio", tab: "rig" },
    ui: { label: "Interfaz UI", starter: "ui", mode: "uimaker", tab: null },
    voxel: { label: "Esculpido Voxel", starter: "voxel", mode: "studio", tab: "mod" },
  };

  const hub = {
    mode: "projects", // Default landing screen: Projects Home Menu!
    htab: "projects", // "projects" | "presets"
    pkindFilter: "all_filter",
    category: "All",
    search: "",
    folders: [],
    standalone: [],
    presets: [],
    openFolderId: null,
    modalKind: "all",
    lastRenderVer: -1,
  };
  window.mfHubMode = "projects";

  const el = (id) => document.getElementById(id);

  function fmtBytes(n) {
    if (!n) return "0 B";
    if (n < 1024) return `${n} B`;
    if (n < 1048576) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / 1048576).toFixed(2)} MB`;
  }

  function fmtAgo(tsMs) {
    if (!tsMs) return "";
    const s = Math.max(0, Math.floor((Date.now() - tsMs) / 1000));
    if (s < 10) return "ahora";
    if (s < 60) return `hace ${s}s`;
    if (s < 3600) return `hace ${Math.floor(s / 60)}m`;
    if (s < 86400) return `hace ${Math.floor(s / 3600)}h`;
    return `hace ${Math.floor(s / 86400)}d`;
  }

  // ===== 1. MODE SWITCHER =====
  function setStudioMode(mode) {
    hub.mode = mode;
    window.mfHubMode = mode;
    document.querySelectorAll(".mode-pill").forEach((b) => {
      b.classList.toggle("active", b.dataset.mode === mode);
    });
    const projectHub = el("projectHub");
    const vfxBar = el("animeVfxBar");
    if (mode === "projects") {
      projectHub?.classList.remove("hidden");
      vfxBar?.classList.add("hidden");
      el("aiDrawer")?.classList.add("hidden");
      loadProjectsHub();
    } else if (mode === "vfx") {
      projectHub?.classList.add("hidden");
      vfxBar?.classList.remove("hidden");
      if (typeof switchTab === "function") switchTab("vfx");
    } else if (mode === "uimaker") {
      projectHub?.classList.add("hidden");
      vfxBar?.classList.add("hidden");
      if (typeof openUiMaker === "function") openUiMaker();
      else el("btnOpenUiMaker")?.click();
    } else {
      projectHub?.classList.add("hidden");
      vfxBar?.classList.add("hidden");
    }
  }
  window.setStudioMode = setStudioMode;

  document.querySelectorAll(".mode-pill").forEach((b) => {
    b.addEventListener("click", () => setStudioMode(b.dataset.mode));
  });
  el("btnHubBack")?.addEventListener("click", () => setStudioMode("studio"));
  el("btnBrandHome")?.addEventListener("click", () => {
    hub.openFolderId = null;
    setHubTab("projects");
    setStudioMode("projects");
  });
  el("activeProjPill")?.addEventListener("click", () => {
    hub.openFolderId = window.mfWorkspace?.activeProject || null;
    setHubTab("projects");
    setStudioMode("projects");
  });

  document.addEventListener("click", async (e) => {
    if (e.target && e.target.id === "btnCloseUiMaker") {
      setStudioMode("projects");
    } else if (e.target && e.target.id === "btnUiSaveToProject") {
      if (!window.uiMakerState?.spec) return window.showToast("No hay UI cargada para guardar", "warn");
      const proj = window.mfWorkspace?.activeProject || hub.openFolderId || null;
      const defaultName = `pantalla_ui_${new Date().toISOString().slice(14, 19).replace(":", "")}`;
      const name = window.prompt(
        proj ? `Guardar UI dentro del proyecto "${proj}" como:` : "Guardar UI en projects/ como:",
        defaultName
      );
      if (!name || !name.trim()) return;
      const r = await fetch("/api/projects/save-ui", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name: name.trim(), project: proj, spec: window.uiMakerState.spec }),
      });
      const d = await r.json();
      if (d.ok) {
        window.showToast(`UI guardada: ${d.file}`, "ok");
        loadProjectsHub();
      } else {
        window.showToast(d.error || "Error al guardar UI", "warn");
      }
    }
  });

  // ===== 2. EXPORT POPOVER =====
  const expPop = el("exportPopover");
  el("btnExportMenu")?.addEventListener("click", (e) => {
    e.stopPropagation();
    expPop?.classList.toggle("hidden");
  });
  document.addEventListener("click", (e) => {
    if (expPop && !expPop.classList.contains("hidden") && !expPop.contains(e.target) && e.target.id !== "btnExportMenu") {
      expPop.classList.add("hidden");
    }
  });
  expPop?.querySelectorAll("button").forEach((b) => {
    b.addEventListener("click", () => expPop.classList.add("hidden"));
  });

  // ===== 3. HUB SUB-TABS =====
  function setHubTab(tab) {
    hub.htab = tab;
    document.querySelectorAll(".hub-main-tab").forEach((b) => {
      b.classList.toggle("active", b.dataset.htab === tab);
    });
    el("hubTabProjects")?.classList.toggle("hidden", tab !== "projects");
    el("hubTabPresets")?.classList.toggle("hidden", tab !== "presets");
    if (tab === "presets") renderPresetsGrid();
    if (tab === "projects") renderProjectsView();
  }
  document.querySelectorAll(".hub-main-tab").forEach((b) => {
    b.addEventListener("click", () => setHubTab(b.dataset.htab));
  });

  // ===== 4. FEATURED INITIAL AI LIVE PROJECT CARD =====
  function renderAiHeroCard() {
    const box = el("aiHeroCard");
    if (!box) return;
    const ws = window.mfWorkspace || {};
    const sceneObjs = state?.scene?.objects?.length ?? 0;
    const sceneVer = state?.scene?.version ?? 0;
    const mediaList = ws.media || [];
    const latestMedia = mediaList[0] || null;
    const lastEv = (ws.history || [])[0];

    let stateColor = "var(--ok)";
    let stateLabel = "Conectada en vivo";
    let desc = "Cuando tu agente IA cree modelos 3D, efectos VFX, animaciones o UIs por MCP, veras su trabajo y las imagenes o GIFs que te envie aqui en tiempo real.";

    if (ws.aiActive) {
      stateColor = "var(--accent)";
      stateLabel = `Trabajando: ${ws.aiActive.action_label || ws.aiActive.tool}`;
      desc = ws.aiActive.summary || "La IA esta modificando la escena ahora mismo.";
    } else if (latestMedia) {
      desc = latestMedia.message
        ? `La IA envio "${latestMedia.title}": ${latestMedia.message}`
        : `Ultima vista previa enviada por la IA: ${latestMedia.title}`;
    } else if (lastEv) {
      desc = `Ultimo paso de la IA: ${lastEv.action_label || lastEv.tool} (${lastEv.summary}).`;
    }

    const activeLabel = ws.activeProject
      ? `${ws.activeProject.replace(/_/g, " ")}${ws.activeAsset ? ` / ${ws.activeAsset}` : ""}`
      : "Sesion en vivo de la IA";
    const previewSrc = latestMedia ? latestMedia.url : `/api/render.png?res=420&v=${sceneVer}`;

    box.innerHTML = `
      <div class="ai-hero-preview">
        <span class="ai-hero-state"><span class="ai-dot" style="background:${stateColor};"></span>${escHtml(stateLabel)}</span>
        <img id="aiHeroThumb" src="${escHtml(previewSrc)}" alt="Vista en vivo de la escena actual" />
      </div>
      <div class="ai-hero-info">
        <h2>${escHtml(activeLabel)}</h2>
        <p>${escHtml(desc)}</p>
        <div class="ai-hero-meta">
          <span>Piezas en escena: <strong>${sceneObjs}</strong></span>
          <span>Acciones IA: <strong>${(ws.history || []).length}</strong></span>
          <span>Imagenes / GIFs: <strong>${mediaList.length}</strong></span>
        </div>
        <div class="ai-hero-actions">
          <button class="btn-accent" id="btnHeroWatchAi">Ver en tiempo real</button>
          ${latestMedia ? `<button class="btn-soft" id="btnHeroViewMedia">Revisar ultima imagen</button>` : ""}
          <button id="btnHeroSaveAsProj">Guardar en un proyecto</button>
        </div>
      </div>`;

    el("btnHeroWatchAi").onclick = () => {
      setStudioMode("studio");
      el("aiDrawer")?.classList.remove("hidden");
    };
    el("btnHeroViewMedia")?.addEventListener("click", () => {
      if (typeof window.openAiMediaLightbox === "function") window.openAiMediaLightbox(latestMedia);
    });
    el("btnHeroSaveAsProj").onclick = () => openNewProjectModal("all", "current");
  }

  // ===== 5. LOAD & RENDER PROJECTS HOME =====
  async function loadProjectsHub() {
    try {
      const resp = await fetch("/api/projects");
      const data = await resp.json();
      hub.folders = data.folders || [];
      hub.standalone = data.projects || [];
      hub.presets = data.presets || [];
      if (el("hubProjCount")) el("hubProjCount").textContent = String(hub.folders.length + hub.standalone.length);
      if (el("hubPresetCount")) el("hubPresetCount").textContent = String(hub.presets.length);
      renderProjectsView();
      if (hub.htab === "presets") renderPresetsGrid();
    } catch (err) {
      if (el("hubFoldersGrid")) {
        el("hubFoldersGrid").innerHTML = `<div class="empty-msg" style="grid-column:1/-1;">No se pudieron cargar los proyectos (${escHtml(String(err))}). Reintenta recargando.</div>`;
      }
    }
  }
  window.onStudioProjectsSync = () => {
    if (hub.mode === "projects") {
      renderAiHeroCard();
      loadProjectsHub();
    }
  };

  function renderProjectsView() {
    const detail = el("hubProjectDetail");
    const overview = el("hubProjectsOverview");
    if (!detail || !overview) return;

    const openProj = hub.openFolderId ? hub.folders.find((f) => f.id === hub.openFolderId) : null;
    if (openProj) {
      overview.classList.add("hidden");
      detail.classList.remove("hidden");
      renderProjectDetail(openProj, detail);
      return;
    }

    detail.classList.add("hidden");
    overview.classList.remove("hidden");
    renderAiHeroCard();

    const ws = window.mfWorkspace;
    const q = hub.search.trim().toLowerCase();
    const grid = el("hubFoldersGrid");
    grid.innerHTML = "";

    const matchingFolders = hub.folders.filter((f) => {
      if (hub.pkindFilter !== "all_filter" && (f.kind || "all") !== hub.pkindFilter) return false;
      if (q && !f.name.toLowerCase().includes(q) && !(f.description || "").toLowerCase().includes(q)) return false;
      return true;
    });

    if (matchingFolders.length === 0) {
      const isFiltered = q || hub.pkindFilter !== "all_filter";
      grid.innerHTML = isFiltered
        ? `<div class="empty-msg" style="grid-column:1/-1;"><div class="empty-title">Sin coincidencias</div><p>No hay proyectos con ese filtro. Prueba cambiar la categoria o crear uno nuevo.</p></div>`
        : `<div class="empty-msg" style="grid-column:1/-1;"><div class="empty-title">Aun no tienes proyectos guardados</div><p>Elige un tipo arriba (Modelo 3D, VFX, Animacion, UI, Voxel o Todo en Uno) para crear tu primer proyecto en 1 clic.</p></div>`;
    } else {
      for (const f of matchingFolders) {
        const isActive = ws?.activeProject === f.id;
        const kmeta = KIND_META[f.kind] || KIND_META.all;
        const card = document.createElement("div");
        card.className = "proj-folder-card" + (isActive ? " active-proj" : "");
        const coverHtml = f.cover
          ? `<img src="${f.cover}&_=${f.updated_ms}" alt="${escHtml(f.name)}" loading="lazy" />`
          : `<div class="proj-folder-placeholder"><svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6"><path d="M3 7a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7z"/></svg><span>Carpeta vacia</span></div>`;
        card.innerHTML = `
          <div class="proj-folder-cover">
            ${coverHtml}
            <div class="proj-folder-badges">
              <span class="proj-kind-tag">${escHtml(kmeta.label)}</span>
              <div style="display:flex;gap:4px;">
                ${isActive ? `<span class="proj-pill-live">${ws?.aiActive ? "IA ACTIVA" : "ACTIVO"}</span>` : ""}
                ${f.pending_notes > 0 ? `<span class="proj-pill-notes">${f.pending_notes} nota${f.pending_notes > 1 ? "s" : ""}</span>` : ""}
              </div>
            </div>
          </div>
          <div class="proj-folder-body">
            <div class="proj-folder-title">${escHtml(f.name)}</div>
            <div class="proj-folder-desc">${escHtml(f.description || kmeta.label)}</div>
            <div class="proj-folder-meta">
              <span>${f.asset_count} archivo${f.asset_count === 1 ? "" : "s"} · ${fmtAgo(f.updated_ms)}</span>
              <button class="btn-mini btn-danger proj-del-btn" title="Borrar proyecto">Borrar</button>
            </div>
          </div>`;
        card.querySelector(".proj-del-btn").onclick = async (e) => {
          e.stopPropagation();
          if (!window.confirm(`Borrar el proyecto "${f.name}" y todos sus archivos?`)) return;
          await fetch("/api/projects/delete", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ delete_project: f.id }),
          });
          window.showToast(`Proyecto "${f.name}" eliminado`, "info");
          loadProjectsHub();
        };
        card.onclick = () => {
          hub.openFolderId = f.id;
          fetch("/api/workspace/select", {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ project: f.id }),
          });
          renderProjectsView();
        };
        grid.appendChild(card);
      }
    }

    const stWrap = el("hubStandaloneWrap");
    const stGrid = el("hubStandaloneGrid");
    const matchingFiles = hub.standalone.filter((p) => !q || p.name.toLowerCase().includes(q) || p.file.toLowerCase().includes(q));
    if (stWrap && stGrid) {
      stWrap.classList.toggle("hidden", matchingFiles.length === 0);
      stGrid.innerHTML = "";
      for (const p of matchingFiles) stGrid.appendChild(buildAssetCard(p));
    }
  }

  // ===== 6. PROJECT DETAIL BOARD (Create ANYTHING inside a project!) =====
  async function createAssetInsideProject(projId, kind) {
    const suffix = new Date().toISOString().slice(14, 19).replace(":", "");
    if (kind === "ui") {
      setStudioMode("uimaker");
      window.showToast(`Editando nueva UI para "${projId}". Pulsa Guardar en Proyecto al terminar.`, "ok");
      return;
    }
    if (kind === "preset") {
      setHubTab("presets");
      window.showToast(`Elige cualquier plantilla 3D para cargarla en "${projId}"`, "ok");
      return;
    }
    const recipes = {
      model: { stem: `modelo_${suffix}`, dsl: "clear; env studio; rbox pieza_base 1.2,1.2,1.2,0.1,3 @0,0.6,0; cam auto hero", mode: "studio", tab: "obj" },
      vfx: { stem: `vfx_${suffix}`, dsl: "clear; preset roblox_r6_studs; fx_anime hollow_purple hp c1=#f59e0b c2=#ef4444 scale=1.0 t_fire=0.45 parent=@r6:RightHand; cam auto hero", mode: "vfx", tab: "vfx" },
      anim: { stem: `anim_${suffix}`, dsl: "clear; preset roblox_r6_studs; anim_preset r6 idle; cam auto hero", mode: "studio", tab: "rig" },
      voxel: { stem: `voxel_${suffix}`, dsl: "clear; preset royal_knight; cam auto hero", mode: "studio", tab: "mod" },
    };
    const r = recipes[kind] || recipes.model;
    await execDsl(r.dsl);
    if (typeof syncCameraFromScene === "function") syncCameraFromScene();
    await fetch("/api/projects/save", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ name: r.stem, project: projId }),
    });
    setStudioMode(r.mode);
    if (r.tab && typeof switchTab === "function") switchTab(r.tab);
    window.showToast(`Creado ${r.stem}.mf en ${projId}`, "ok");
  }

  function renderProjectDetail(proj, container) {
    const kmeta = KIND_META[proj.kind] || KIND_META.all;
    container.innerHTML = `
      <div class="pd-head">
        <div>
          <button class="btn-mini" id="btnPdBack">&larr; Todos los proyectos</button>
          <h2>${escHtml(proj.name)} <span class="badge">${escHtml(kmeta.label)}</span></h2>
          <p class="muted" style="font-size:12px;margin-top:3px;">${escHtml(proj.description || "Carpeta de proyecto MeshForge")}</p>
        </div>
        <div class="toolbar-group">
          <button class="btn-soft" id="btnPdSaveHere">Guardar escena actual</button>
          <button class="btn-accent" id="btnPdOpenStudio">Abrir Estudio 3D</button>
        </div>
      </div>

      <div class="pd-create-bar">
        <span class="pd-create-lbl">Crear nuevo aqui:</span>
        <button class="btn-mini btn-soft" data-add-asset="model">+ Modelo 3D</button>
        <button class="btn-mini btn-soft" data-add-asset="vfx">+ Efecto VFX</button>
        <button class="btn-mini btn-soft" data-add-asset="anim">+ Animacion / Rig</button>
        <button class="btn-mini btn-soft" data-add-asset="voxel">+ Esculpido Voxel</button>
        <button class="btn-mini btn-soft" data-add-asset="ui">+ Interfaz UI</button>
        <button class="btn-mini" data-add-asset="preset">+ Desde Plantilla</button>
      </div>

      <div class="hub-section-head" style="margin-top:0;">
        <h3 class="hub-section-title">Archivos del proyecto (${proj.assets.length})</h3>
      </div>
      <div id="pdAssetsGrid" class="hub-grid"></div>`;

    el("btnPdBack").onclick = () => { hub.openFolderId = null; renderProjectsView(); };
    el("btnPdOpenStudio").onclick = () => setStudioMode("studio");
    el("btnPdSaveHere").onclick = () => openSaveDialog(proj.id);
    container.querySelectorAll("[data-add-asset]").forEach((b) => {
      b.onclick = () => createAssetInsideProject(proj.id, b.dataset.addAsset);
    });

    const grid = el("pdAssetsGrid");
    if (!proj.assets || proj.assets.length === 0) {
      grid.innerHTML = `<div class="empty-msg" style="grid-column:1/-1;">Esta carpeta todavia esta vacia. Usa la barra <strong>Crear nuevo aqui</strong> arriba para anadir un modelo 3D, efecto VFX, animacion, voxel o interfaz UI.</div>`;
    } else {
      for (const a of proj.assets) grid.appendChild(buildAssetCard(a));
    }
  }

  function buildAssetCard(item) {
    const card = document.createElement("div");
    card.className = "hub-card";
    const thumbHtml = item.thumb
      ? `<img src="${item.thumb}${item.thumb.includes("?") ? "&" : "?"}_=${item.modified_ms}" alt="${escHtml(item.name)}" loading="lazy" />`
      : `<div class="muted" style="font-size:12px;font-weight:700;">${escHtml((item.kind || "3D").toUpperCase())}</div>`;
    card.innerHTML = `
      <div class="hub-card-thumb">
        <span class="hub-card-tag">${escHtml((item.kind || "3D").toUpperCase())}</span>
        ${thumbHtml}
      </div>
      <div class="hub-card-body">
        <div class="hub-card-name">${escHtml(item.name)}</div>
        <div class="hub-card-desc">${escHtml(item.file)} · ${fmtBytes(item.bytes)} · ${fmtAgo(item.modified_ms)}</div>
        <div class="hub-card-actions">
          <button class="btn-mini btn-accent hub-open-btn" style="flex:1;">Abrir</button>
          <button class="btn-mini btn-danger hub-del-btn">Borrar</button>
        </div>
      </div>`;
    card.querySelector(".hub-open-btn").onclick = (e) => { e.stopPropagation(); openSavedAsset(item); };
    card.querySelector(".hub-del-btn").onclick = async (e) => {
      e.stopPropagation();
      if (!window.confirm(`Borrar "${item.file}"?`)) return;
      await fetch("/api/projects/delete", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ folder: item.folder, file: item.file }),
      });
      window.showToast(`Eliminado: ${item.file}`, "info");
      loadProjectsHub();
    };
    card.onclick = () => openSavedAsset(item);
    return card;
  }

  async function openSavedAsset(item) {
    if (item.kind === "render") {
      window.open(`/api/projects/file?folder=${encodeURIComponent(item.folder)}&file=${encodeURIComponent(item.file)}`);
      return;
    }
    if (item.kind === "ui") {
      const r = await fetch(`/api/projects/file?folder=${encodeURIComponent(item.folder)}&file=${encodeURIComponent(item.file)}`);
      const spec = await r.json();
      setStudioMode("uimaker");
      setTimeout(() => {
        if (window.uiMakerState) { uiMakerState.spec = spec; uiMakerState.selectedIdx = 0; renderUiMakerAll(); }
      }, 80);
      return;
    }
    const resp = await fetch("/api/projects/open", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ folder: item.folder, file: item.file }),
    });
    const data = await resp.json();
    if (data.ok) {
      const low = item.name.toLowerCase();
      setStudioMode(low.includes("vfx") ? "vfx" : "studio");
      if (low.includes("anim") && typeof switchTab === "function") switchTab("rig");
      if (typeof refreshScene === "function") {
        refreshScene(data.version).then(() => typeof syncCameraFromScene === "function" && syncCameraFromScene());
      }
      window.showToast(`Abierto: ${item.name}`, "ok");
    } else {
      window.showToast(data.error || "No se pudo abrir", "warn");
    }
  }

  function renderPresetsGrid() {
    const grid = el("hubGrid");
    if (!grid) return;
    const q = hub.search.trim().toLowerCase();
    grid.innerHTML = "";
    let count = 0;
    for (const pr of hub.presets) {
      if (hub.category !== "All" && pr.category !== hub.category) continue;
      if (q && !pr.name.toLowerCase().includes(q) && !pr.desc.toLowerCase().includes(q) && !pr.category.toLowerCase().includes(q)) continue;
      count++;
      const card = document.createElement("div");
      card.className = "hub-card";
      card.innerHTML = `
        <div class="hub-card-thumb">
          <span class="hub-card-tag">${escHtml(pr.category)}</span>
          <img src="${pr.thumb}" alt="${escHtml(pr.name)}" loading="lazy" />
        </div>
        <div class="hub-card-body">
          <div class="hub-card-name">${escHtml(pr.name)}</div>
          <div class="hub-card-desc">${escHtml(pr.desc)}</div>
        </div>`;
      card.onclick = () => {
        setStudioMode("studio");
        execDsl(`preset ${pr.name}`).then(() => typeof syncCameraFromScene === "function" && syncCameraFromScene());
        window.showToast(`Plantilla "${pr.name}" cargada`, "ok");
      };
      grid.appendChild(card);
    }
    if (count === 0) {
      grid.innerHTML = `<div class="empty-msg" style="grid-column:1/-1;">No hay plantillas que coincidan con tu busqueda.</div>`;
    }
  }

  // Filters & search
  document.querySelectorAll("#projKindFilters .hub-cat").forEach((btn) => {
    btn.addEventListener("click", () => {
      hub.pkindFilter = btn.dataset.pkind;
      document.querySelectorAll("#projKindFilters .hub-cat").forEach((x) => x.classList.toggle("active", x.dataset.pkind === hub.pkindFilter));
      renderProjectsView();
    });
  });
  document.querySelectorAll("#hubTabPresets .hub-cat").forEach((btn) => {
    btn.addEventListener("click", () => {
      hub.category = btn.dataset.cat;
      document.querySelectorAll("#hubTabPresets .hub-cat").forEach((x) => x.classList.toggle("active", x.dataset.cat === hub.category));
      renderPresetsGrid();
    });
  });
  el("hubSearch")?.addEventListener("input", (e) => {
    hub.search = e.target.value;
    if (hub.htab === "presets") renderPresetsGrid();
    else renderProjectsView();
  });

  // ===== 7. CREATE PROJECT MODAL (All 6 Types!) =====
  function setModalKind(kind) {
    hub.modalKind = KIND_META[kind] ? kind : "all";
    document.querySelectorAll("#newProjKindGrid .dlg-type-opt").forEach((b) => {
      b.classList.toggle("active", b.dataset.kind === hub.modalKind);
    });
  }
  document.querySelectorAll("#newProjKindGrid .dlg-type-opt").forEach((b) => {
    b.addEventListener("click", () => setModalKind(b.dataset.kind));
  });

  function openNewProjectModal(kind = "all", starterMode = "auto") {
    setModalKind(kind);
    if (el("newProjStarter")) el("newProjStarter").value = starterMode;
    el("newProjectModal")?.classList.remove("hidden");
    const inp = el("newProjName");
    if (inp) { inp.value = ""; inp.focus(); }
    if (el("newProjDesc")) el("newProjDesc").value = "";
  }
  document.querySelectorAll("[data-new-kind]").forEach((b) => {
    b.addEventListener("click", () => openNewProjectModal(b.dataset.newKind, "auto"));
  });
  el("btnHubNewProject")?.addEventListener("click", () => openNewProjectModal("all", "auto"));
  el("btnCancelNewProj")?.addEventListener("click", () => el("newProjectModal")?.classList.add("hidden"));
  el("newProjectModal")?.addEventListener("click", (e) => {
    if (e.target.id === "newProjectModal") el("newProjectModal").classList.add("hidden");
  });

  el("btnConfirmNewProj")?.addEventListener("click", async () => {
    const name = el("newProjName")?.value.trim();
    const description = el("newProjDesc")?.value.trim() || "";
    const starterChoice = el("newProjStarter")?.value || "auto";
    if (!name) return window.showToast("Escribe un nombre para el proyecto", "warn");

    const kmeta = KIND_META[hub.modalKind] || KIND_META.all;
    const starter = starterChoice === "auto" ? kmeta.starter : "";
    const save_current = starterChoice === "current";
    const btn = el("btnConfirmNewProj");
    btn.textContent = "Creando...";
    try {
      const resp = await fetch("/api/projects/create", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name, kind: hub.modalKind, description, starter, save_current }),
      });
      const data = await resp.json();
      if (data.ok) {
        el("newProjectModal")?.classList.add("hidden");
        hub.openFolderId = data.project.id;
        window.showToast(`Proyecto "${data.project.name}" creado`, "ok");
        if (starterChoice === "blank") {
          loadProjectsHub();
        } else {
          if (data.version && typeof refreshScene === "function") {
            await refreshScene(data.version);
            if (typeof syncCameraFromScene === "function") syncCameraFromScene();
          }
          setStudioMode(kmeta.mode);
          if (kmeta.tab && typeof switchTab === "function") switchTab(kmeta.tab);
        }
      } else {
        window.showToast(data.error || "Error al crear proyecto", "warn");
      }
    } finally {
      btn.textContent = "Crear y abrir";
    }
  });

  // ===== 8. SAVE MODEL MODAL =====
  async function openSaveDialog(preferredProj = null) {
    if (hub.folders.length === 0) {
      try {
        const d = await (await fetch("/api/projects")).json();
        hub.folders = d.folders || [];
      } catch {}
    }
    const sel = el("saveProjectFolder");
    if (sel) {
      const target = preferredProj || window.mfWorkspace?.activeProject || "";
      sel.innerHTML = `<option value="">(Archivo suelto en projects/)</option>` +
        hub.folders.map((f) => `<option value="${escHtml(f.id)}">${escHtml(f.name)}</option>`).join("");
      sel.value = target;
    }
    const inp = el("saveProjectName");
    if (inp) {
      const curAsset = (window.mfWorkspace?.activeAsset || "").replace(/\.(mf|mforge)$/i, "");
      inp.value = curAsset || `modelo_${new Date().toISOString().slice(11, 16).replace(":", "")}`;
    }
    el("saveProjectModal")?.classList.remove("hidden");
    inp?.focus();
    inp?.select();
  }
  el("btnSaveProject")?.addEventListener("click", () => openSaveDialog());
  el("btnHubSaveCur")?.addEventListener("click", () => openSaveDialog(hub.openFolderId));
  el("btnAiSaveProj")?.addEventListener("click", () => openSaveDialog());
  el("btnCancelSaveProj")?.addEventListener("click", () => el("saveProjectModal")?.classList.add("hidden"));
  el("saveProjectModal")?.addEventListener("click", (e) => {
    if (e.target.id === "saveProjectModal") el("saveProjectModal").classList.add("hidden");
  });
  el("btnConfirmSaveProj")?.addEventListener("click", async () => {
    const name = el("saveProjectName")?.value.trim();
    const project = el("saveProjectFolder")?.value || null;
    if (!name) return;
    const btn = el("btnConfirmSaveProj");
    btn.textContent = "Guardando...";
    try {
      const resp = await fetch("/api/projects/save", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name, project }),
      });
      const data = await resp.json();
      if (data.ok) {
        el("saveProjectModal")?.classList.add("hidden");
        window.showToast(`Guardado: ${data.file}`, "ok");
        if (hub.mode === "projects") loadProjectsHub();
      } else {
        window.showToast(data.error || "Error al guardar", "warn");
      }
    } finally {
      btn.textContent = "Guardar";
    }
  });

  // ===== 9. QUICK CONTROLS (Blank, Anime VFX Bar, Voxel) =====
  el("btnHubNewBlank")?.addEventListener("click", () => {
    setStudioMode("studio");
    execDsl("clear; env studio; rbox starter 1,1,1,0.08,2 @0,0.5,0");
  });
  el("btnSpawnAnimeSkill")?.addEventListener("click", () => {
    const tpl = el("animeSkillTpl")?.value || "hollow_purple";
    const c1 = el("animeC1")?.value || "#f59e0b";
    const c2 = el("animeC2")?.value || "#ef4444";
    const parent = tpl === "awakening_aura" || tpl === "domain_horizon" ? "@r6:Feet" : "@r6:RightHand";
    execDsl(`clear; preset roblox_r6_studs; fx_anime ${tpl} ${tpl} c1=${c1} c2=${c2} scale=1.0 t_fire=0.42 parent=${parent}`)
      .then(() => {
        if (typeof syncCameraFromScene === "function") syncCameraFromScene();
        if (el("avbStatus")) { el("avbStatus").className = "avb-status ok"; el("avbStatus").textContent = `Listo: ${tpl} en R6`; }
      });
  });
  el("btnAnimeAudit")?.addEventListener("click", async () => {
    const st = el("avbStatus");
    if (st) st.textContent = "Auditando...";
    try {
      const d = await (await fetch("/api/vfx/audit?samples=12")).json();
      const warns = (d.warnings || []).length;
      if (st) { st.className = "avb-status " + (d.ok ? "ok" : "warn"); st.textContent = d.ok ? "Auditoria: OK (0 avisos)" : `${warns} aviso(s): pulsa Auto-Arreglar`; }
    } catch { if (st) st.textContent = "Error"; }
  });
  el("btnAnimeAutoFix")?.addEventListener("click", async () => {
    const st = el("avbStatus");
    if (st) st.textContent = "Arreglando...";
    try {
      const d = await (await fetch("/api/vfx/autofix", { method: "POST", body: "{}" })).json();
      const n = (d.fixed || []).length;
      if (st) { st.className = "avb-status " + (d.audit?.ok ? "ok" : "warn"); st.textContent = n > 0 ? `Corregidos ${n} problemas` : "Todo limpio"; }
      if (typeof refreshScene === "function") refreshScene(d.version);
    } catch { if (st) st.textContent = "Error"; }
  });
  el("btnAnimeGif")?.addEventListener("click", () => window.open("/api/anim/loop.gif?res=360&frames=24&fps=24"));

  el("voxCellRange")?.addEventListener("input", (e) => {
    if (el("valVoxCell")) el("valVoxCell").textContent = Number(e.target.value).toFixed(3);
  });
  function runVoxelMergeAll() {
    const cell = el("voxCellRange")?.value || "0.05";
    execDsl(`vox_merge voxel_sculpt * cell=${cell} ao=0.52 solid=1 greedy=1`);
    window.showToast("Escena convertida a Voxel", "ok");
  }
  el("btnVoxelMergeAll")?.addEventListener("click", runVoxelMergeAll);
  el("btnQuickVoxel")?.addEventListener("click", runVoxelMergeAll);
  el("btnQuickKatana")?.addEventListener("click", () => {
    const seed = Math.floor(Math.random() * 900 + 10);
    execDsl(`clear; forge katana seed=${seed} style=cyber; cam auto hero`)
      .then(() => typeof syncCameraFromScene === "function" && syncCameraFromScene());
  });
  el("btnQuickR6")?.addEventListener("click", () => {
    execDsl("clear; preset roblox_r6_studs").then(() => typeof syncCameraFromScene === "function" && syncCameraFromScene());
  });
  el("btnStampLion")?.addEventListener("click", () => {
    if (!state?.selectedId) return window.showToast("Selecciona primero un objeto voxel", "warn");
    execDsl(`vox_stamp ${state.selectedId} front "G=#f6c438,C=#4ef4ff" "..............|.....GG.......|....GGGG.G....|....GG..GG....|.....GGGG.....|....GGGGGG....|...GG.CC.GG...|....GGCCGG....|.....GGGG.....|....GG..GG....|...GG....GG...|...G......G...|.............." pad=0.12`);
  });

  // Boot straight into Projects Home Menu!
  loadProjectsHub();
})();

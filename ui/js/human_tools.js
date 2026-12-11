// MeshForge Studio — Human-First Tools: 1-Click Materials, Live Sliders,
// Viewport Tool Rail, Simple/Pro Toggle, ES/EN Switch & Toasts

(() => {
  const $id = (x) => document.getElementById(x);

  // ===== 1. NON-BLOCKING TOASTS =====
  window.showToast = (msg, kind = "info") => {
    const stack = $id("toastStack");
    if (!stack) return;
    const t = document.createElement("div");
    t.className = `mf-toast ${kind}`;
    t.textContent = msg;
    stack.appendChild(t);
    setTimeout(() => {
      t.style.opacity = "0";
      t.style.transition = "opacity 0.25s";
      setTimeout(() => t.remove(), 260);
    }, 2600);
  };

  // ===== 2. SIMPLE / PRO MODE TOGGLE =====
  let isPro = localStorage.getItem("mf_ui_pro") === "1";
  function applySimplePro() {
    document.body.classList.toggle("mode-simple", !isPro);
    const btn = $id("btnToggleSimplePro");
    if (btn) {
      btn.classList.toggle("is-pro", isPro);
      btn.textContent = isPro ? "Modo Pro" : "Sencillo";
    }
  }
  $id("btnToggleSimplePro")?.addEventListener("click", () => {
    isPro = !isPro;
    localStorage.setItem("mf_ui_pro", isPro ? "1" : "0");
    applySimplePro();
    window.showToast(isPro ? "Vista Pro activada (todas las herramientas)" : "Vista Sencilla activada", "ok");
  });
  applySimplePro();

  // ===== 3. LIGHTWEIGHT ES / EN LANGUAGE SWITCH =====
  let lang = localStorage.getItem("mf_lang") || "es";
  const I18N = {
    es: {
      mode_projects: "Proyectos",
      mode_studio: "Estudio 3D",
      quick_create: "Crear Rapido",
      scene_objects: "Objetos",
      materials: "Materiales",
    },
    en: {
      mode_projects: "Projects",
      mode_studio: "3D Studio",
      quick_create: "Quick Create",
      scene_objects: "Objects",
      materials: "Materials",
    },
  };
  function applyLang() {
    const dict = I18N[lang] || I18N.es;
    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.dataset.i18n;
      if (dict[k]) el.textContent = dict[k];
    });
    const b = $id("btnLangToggle");
    if (b) b.textContent = lang.toUpperCase();
  }
  $id("btnLangToggle")?.addEventListener("click", () => {
    lang = lang === "es" ? "en" : "es";
    localStorage.setItem("mf_lang", lang);
    applyLang();
  });
  applyLang();

  // ===== 4. FLOATING VIEWPORT TOOL RAIL =====
  function requireSelected(actionName) {
    if (!state?.selectedId) {
      window.showToast(`Selecciona primero una pieza 3D para ${actionName}`, "warn");
      return false;
    }
    return true;
  }
  $id("toolMove")?.addEventListener("click", () => { if (requireSelected("mover")) startModal("G"); });
  $id("toolRotate")?.addEventListener("click", () => { if (requireSelected("rotar")) startModal("R"); });
  $id("toolScale")?.addEventListener("click", () => { if (requireSelected("escalar")) startModal("S"); });
  $id("toolDuplicate")?.addEventListener("click", () => {
    if (requireSelected("duplicar")) { $id("btnObjClone")?.click(); window.showToast("Pieza duplicada", "ok"); }
  });
  $id("toolGround")?.addEventListener("click", () => {
    if (state?.selectedId) { $id("btnObjGround")?.click(); window.showToast("Apoyado en el suelo", "ok"); }
    else { execDsl("ground all", false); window.showToast("Toda la escena apoyada al suelo", "ok"); }
  });
  $id("toolDelete")?.addEventListener("click", () => {
    if (requireSelected("eliminar")) { $id("btnObjDel")?.click(); window.showToast("Pieza eliminada", "info"); }
  });

  // View Options Popover
  const viewPop = $id("viewOptsPopover");
  $id("btnViewOpts")?.addEventListener("click", (e) => {
    e.stopPropagation();
    viewPop?.classList.toggle("hidden");
  });
  document.addEventListener("click", (e) => {
    if (viewPop && !viewPop.classList.contains("hidden") && !viewPop.contains(e.target) && e.target.id !== "btnViewOpts") {
      viewPop.classList.add("hidden");
    }
  });

  // ===== 5. 1-CLICK VISUAL MATERIAL PRESETS =====
  const MAT_PRESETS = [
    { name: "Oro", grad: "radial-gradient(circle at 30% 30%, #fff4b8, #f5b932 55%, #8a5a08)", cmd: "#f6c438 r=0.18 m=0.95 cc=0.2 shade=pbr tex=none" },
    { name: "Cromo", grad: "radial-gradient(circle at 30% 30%, #ffffff, #cbd5e1 50%, #475569)", cmd: "#dce4f0 r=0.08 m=1.0 cc=0.3 shade=pbr tex=none" },
    { name: "Cristal", grad: "radial-gradient(circle at 30% 30%, #e0f7ff, #7dd3fc 55%, #0369a1)", cmd: "#bae6fd r=0.05 m=0.0 tr=0.88 cc=0.6 shade=pbr tex=none" },
    { name: "Neon", grad: "radial-gradient(circle at 30% 30%, #ffffff, #38bdf8 48%, #4f46e5)", cmd: "#38bdf8 r=0.2 m=0.1 e=#38bdf8 ei=2.4 shade=pbr tex=none" },
    { name: "Mate", grad: "radial-gradient(circle at 30% 30%, #94a3b8, #475569 65%, #1e293b)", cmd: "#64748b r=0.82 m=0.0 shade=pbr tex=none" },
    { name: "Madera", grad: "radial-gradient(circle at 30% 30%, #d49b6a, #8b542f 60%, #4a2810)", cmd: "#a46a3e r=0.68 m=0.0 shade=pbr tex=wood:#9b5e34,#5c3317,s=4,b=0.7" },
    { name: "Piedra", grad: "radial-gradient(circle at 30% 30%, #cbd5e1, #6b7280 60%, #374151)", cmd: "#8a929e r=0.85 m=0.0 shade=pbr tex=cobble:#7c838f,#4b525c,s=4,b=0.8" },
    { name: "Ladrillo", grad: "radial-gradient(circle at 30% 30%, #f87171, #a64432 60%, #5c1f16)", cmd: "#a64432 r=0.82 m=0.0 shade=pbr tex=brick:#a64432,#d6cfc2,s=4,b=0.8" },
    { name: "Marmol", grad: "radial-gradient(circle at 30% 30%, #ffffff, #e2e8f0 60%, #94a3b8)", cmd: "#f1f5f9 r=0.22 m=0.0 cc=0.4 shade=pbr tex=marble:#f4f4f6,#8e99a8,s=3,b=0.35" },
    { name: "Lava", grad: "radial-gradient(circle at 30% 30%, #fef08a, #f97316 50%, #450a0a)", cmd: "#ff5500 r=0.5 m=0.0 e=#ff4400 ei=2.0 shade=pbr tex=lava:#ff6600,#1a0a06,s=4,b=0.9" },
    { name: "Hielo", grad: "radial-gradient(circle at 30% 30%, #f0f9ff, #38bdf8 55%, #0c4a6e)", cmd: "#8ce0ff r=0.14 m=0.05 tr=0.45 cc=0.5 shade=pbr tex=ice:#a5f3fc,#0284c7,s=4,b=0.5" },
    { name: "Anime", grad: "radial-gradient(circle at 30% 30%, #fbcfe8, #ec4899 55%, #831843)", cmd: "#f472b6 r=0.6 m=0.0 shade=toon outline=0.025 tex=none" },
  ];

  const presetGrid = $id("matPresetGrid");
  if (presetGrid) {
    for (const mp of MAT_PRESETS) {
      const btn = document.createElement("button");
      btn.className = "mat-swatch-btn";
      btn.type = "button";
      btn.innerHTML = `<span class="mat-orb" style="background:${mp.grad}"></span><span>${mp.name}</span>`;
      btn.onclick = () => {
        const selObj = state?.scene?.objects?.find((o) => o.id === state.selectedId);
        let matId = selObj?.material || $id("texMatSelect")?.value || "default";
        if (selObj && matId === "default") {
          matId = `m_${selObj.id}`;
          execDsl(`mat ${matId} ${mp.cmd}; set ${selObj.id} m=${matId}`, false);
        } else {
          execDsl(`mat ${matId} ${mp.cmd}`, false);
        }
        window.showToast(`Material "${mp.name}" aplicado`, "ok");
      };
      presetGrid.appendChild(btn);
    }
  }

  // ===== 6. LIVE DEBOUNCED AUTO-APPLY FOR MATERIAL & OBJECT CONTROLS =====
  let matTimer = null;
  function scheduleLiveMatApply() {
    clearTimeout(matTimer);
    matTimer = setTimeout(() => {
      if ($id("texMatSelect")?.value) $id("btnApplyMat")?.click();
    }, 140);
  }
  ["matColor", "matEmissive", "matShade", "matRough", "matMetal", "matEmInt", "matCC", "matTransm", "matOutline", "texKind", "texC1", "texC2"].forEach((id) => {
    $id(id)?.addEventListener("change", scheduleLiveMatApply);
  });

  $id("inpObjMat")?.addEventListener("change", () => {
    if (state?.selectedId) $id("btnObjApply")?.click();
  });

  // Auto-apply transform numbers on Enter or change
  ["posX", "posY", "posZ", "rotX", "rotY", "rotZ", "sclX", "sclY", "sclZ"].forEach((id) => {
    $id(id)?.addEventListener("change", () => {
      if (state?.selectedId) $id("btnObjApply")?.click();
    });
  });

  // Ctrl+S quick save shortcut
  window.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      $id("btnSaveProject")?.click();
    } else if (e.key === "Escape") {
      $id("exportPopover")?.classList.add("hidden");
      $id("viewOptsPopover")?.classList.add("hidden");
      $id("newProjectModal")?.classList.add("hidden");
      $id("saveProjectModal")?.classList.add("hidden");
      $id("mediaLightbox")?.classList.add("hidden");
    }
  });

  // Responsive side panel drawers for narrow screens (<= 900px)
  $id("btnToggleLeftPane")?.addEventListener("click", () => {
    document.querySelector(".left-panel")?.classList.toggle("drawer-open");
    document.querySelector(".right-panel")?.classList.remove("drawer-open");
  });
  $id("btnToggleRightPane")?.addEventListener("click", () => {
    document.querySelector(".right-panel")?.classList.toggle("drawer-open");
    document.querySelector(".left-panel")?.classList.remove("drawer-open");
  });
})();

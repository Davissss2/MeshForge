// MeshForge Studio — 60 FPS WebGL2 PBR/VFX/Rig Render Loop
// --- Render Loop (60 FPS PBR + GPU Skinning + Real-Time Multi-Layer AAA VFX + X-Ray Bones) ---
const elTlScrub = $("tlScrub");
const elTlTimeLabel = $("tlTimeLabel");
let lastT = performance.now();
let lastTlDomMs = 0;
function renderFrame(now) {
  if (document.hidden) {
    lastT = now;
    requestAnimationFrame(renderFrame);
    return;
  }
  const dt = Math.min(0.05, (now - lastT) / 1000);
  lastT = now;
  const tl = state.scene?.timeline;
  const dur = Math.max(0.2, tl?.duration || 2.4);
  if (state.turntable) state.cam.yaw += dt * 0.65;
  if (state.playing) {
    const nextT = state.animTime + dt * (state.animSpeed || 1.0);
    if (state.animLoop) {
      state.animTime = nextT % dur;
    } else if (nextT >= dur) {
      state.animTime = dur;
      state.playing = false;
      $("btnPlay")?.classList.remove("active");
      if ($("tlPlay")) $("tlPlay").textContent = "Play";
    } else {
      state.animTime = nextT;
    }
    if (now - lastTlDomMs > 66) {
      lastTlDomMs = now;
      if (elTlScrub && document.activeElement !== elTlScrub) elTlScrub.value = Math.round((state.animTime / dur) * 1000);
      if (elTlTimeLabel) elTlTimeLabel.textContent = `${state.animTime.toFixed(2)} / ${dur.toFixed(2)}s`;
    }
  }

  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(1, Math.floor(canvas.clientWidth * dpr));
  const h = Math.max(1, Math.floor(canvas.clientHeight * dpr));
  if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }

  const shadeIdx = { pbr: 0, clay: 1, wire: 2, normal: 3 }[state.shadeMode] ?? 0;
  const emitters = state.scene?.emitters || [];
  const useBloom = shadeIdx === 0 && (Object.keys(state.scene?.vfx_stacks || {}).length > 0 || emitters.length > 0);
  const rt = useBloom ? ensureBloomFbos(w, h) : null;
  gl.bindFramebuffer(gl.FRAMEBUFFER, rt ? rt.sceneFbo : null);
  gl.viewport(0, 0, w, h);
  const env = envColors(state.scene?.env || "studio");
  gl.clearColor(env.bg[0], env.bg[1], env.bg[2], 1.0);
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
  gl.enable(gl.DEPTH_TEST);
  gl.depthMask(true);
  gl.enable(gl.BLEND);
  gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

  const activeClip = state.scene?.clips?.[tl?.active_clip];
  const cp = Math.cos(state.cam.pitch);
  const animCamPos = sampleClipTarget(activeClip, "cam", "pos", state.animTime);
  const animCamTgt = sampleClipTarget(activeClip, "cam", "target", state.animTime);
  const animCamFov = sampleClipTarget(activeClip, "cam", "fov", state.animTime);
  const eye = animCamPos || [
    state.cam.target[0] + Math.sin(state.cam.yaw) * cp * state.cam.dist,
    state.cam.target[1] + Math.sin(state.cam.pitch) * state.cam.dist,
    state.cam.target[2] + Math.cos(state.cam.yaw) * cp * state.cam.dist,
  ];
  const camTgt = animCamTgt || state.cam.target;
  const camFov = animCamFov ? Math.max(15, Math.min(110, animCamFov[0])) : state.cam.fov;
  const vp = mulMat4(perspective(camFov, w / h, 0.05, 250), lookAt(eye, camTgt, [0, 1, 0]));
  state.lastVP = vp;
  state.lastEye = eye;

  // 1. Floor Grid
  gl.useProgram(progGrid);
  gl.uniformMatrix4fv(uGrid.uVP, false, vp);
  gl.bindVertexArray(gridObj.vao);
  gl.drawArrays(gl.LINES, 0, gridObj.count);

  // 2. Evaluate all Rig Skeletons & Object Matrices ONCE per frame
  const rigPoses = new Map();
  for (const [rid, rig] of Object.entries(state.scene?.rigs || {})) {
    rigPoses.set(rid, computeRigPose(rig, activeClip, state.animTime));
  }
  state.lastRigPoses = rigPoses;

  const mats = state.scene?.materials || {};
  const vfxStacks = state.scene?.vfx_stacks || {};
  const objMap = new Map((state.scene?.objects || []).map((o) => [o.id, o]));
  const vfxQueue = [];
  let hasExplicitFloor = false;
  for (const m of state.meshes) {
    const obj = objMap.get(m.id);
    if (obj && (obj.kind === "plane" || obj.kind === "terrain" || obj.kind === "floor")) hasExplicitFloor = true;
    m.lastModelMat = resolveObjectMatrix(m, obj, objMap, activeClip, rigPoses, state.animTime);
  }

  const lights = state.scene?.lights || [];
  const lCount = Math.min(6, lights.length);
  for (let i = 0; i < lCount; i++) {
    const l = lights[i], rgb = hexToRgb(l.color);
    lightPosScratch[i*4] = l.pos[0]; lightPosScratch[i*4+1] = l.pos[1]; lightPosScratch[i*4+2] = l.pos[2]; lightPosScratch[i*4+3] = l.kind === "dir" ? 1 : 0;
    lightColScratch[i*4] = rgb[0]; lightColScratch[i*4+1] = rgb[1]; lightColScratch[i*4+2] = rgb[2]; lightColScratch[i*4+3] = l.intensity ?? 1.2;
  }

  // 2B. Real-Time Directional Shadow Map Pass (1024x1024 PCF 3x3)
  let lightVP = identMat4();
  const useShadows = state.shadowsEnabled && shadeIdx === 0 && state.meshes.length > 0 && lights.length > 0;
  if (useShadows) {
    const kl = lights[0];
    const kd = kl.kind === "dir" ? kl.pos : [kl.pos[0] - camTgt[0], kl.pos[1] - camTgt[1], kl.pos[2] - camTgt[2]];
    const klLen = Math.hypot(kd[0], kd[1], kd[2]) || 1;
    const lx = camTgt[0] + (kd[0] / klLen) * 11, ly = camTgt[1] + (kd[1] / klLen) * 11, lz = camTgt[2] + (kd[2] / klLen) * 11;
    lightVP = mulMat4(ortho(-6.5, 6.5, -6.5, 6.5, 0.5, 28), lookAt([lx, ly, lz], camTgt, [0, 1, 0]));
    gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
    gl.viewport(0, 0, shadowSize, shadowSize);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    gl.useProgram(progShadow);
    gl.uniformMatrix4fv(uShadow.uLightVP, false, lightVP);
    for (const m of state.meshes) {
      const mat = mats[m.material];
      if (mat?.vfx && vfxStacks[mat.vfx]) continue;
      const rp = m.rigName ? rigPoses.get(m.rigName) : null;
      gl.uniform1i(uShadow.uSkinned, rp ? 1 : 0);
      if (rp) gl.uniformMatrix4fv(uShadow.uBoneMats, false, rp.skinFlat);
      gl.uniformMatrix4fv(uShadow.uModel, false, m.lastModelMat);
      gl.bindVertexArray(m.vao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ibo);
      gl.drawElements(gl.TRIANGLES, m.iCount, gl.UNSIGNED_INT, 0);
    }
    gl.bindFramebuffer(gl.FRAMEBUFFER, rt ? rt.sceneFbo : null);
    gl.viewport(0, 0, w, h);
  }

  // 3. Opaque PBR Pass (with GPU Skinning, PCF Shadows & Studio Floor Catcher!)
  gl.useProgram(progMesh);
  gl.uniformMatrix4fv(uMesh.uVP, false, vp);
  gl.uniformMatrix4fv(uMesh.uLightVP, false, lightVP);
  gl.uniform3fv(uMesh.uCamPos, eye);
  gl.uniform3fv(uMesh.uSkyTop, env.top);
  gl.uniform3fv(uMesh.uSkyBot, env.bot);
  gl.uniform1i(uMesh.uLightCount, lCount);
  gl.uniform4fv(uMesh.uLightPos, lightPosScratch);
  gl.uniform4fv(uMesh.uLightCol, lightColScratch);
  gl.uniform1i(uMesh.uHasShadow, useShadows ? 1 : 0);
  if (useShadows) {
    gl.activeTexture(gl.TEXTURE2);
    gl.bindTexture(gl.TEXTURE_2D, shadowTex);
    gl.uniform1i(uMesh.uShadowMap, 2);
    if (!hasExplicitFloor) {
      gl.uniform1i(uMesh.uSkinned, 0);
      gl.uniformMatrix4fv(uMesh.uModel, false, identMat4());
      gl.uniform3fv(uMesh.uColor, env.bg);
      gl.uniform3fv(uMesh.uEmissive, [0, 0, 0]);
      gl.uniform1f(uMesh.uEmissiveInt, 0);
      gl.uniform1f(uMesh.uRough, 0.92);
      gl.uniform1f(uMesh.uMetal, 0.0);
      gl.uniform1f(uMesh.uOpacity, 0.55);
      gl.uniform2fv(uMesh.uUvScale, [1, 1]);
      gl.uniform1i(uMesh.uShadeMode, 0);
      gl.uniform1i(uMesh.uMatShade, 0);
      gl.uniform1f(uMesh.uOutlineWidth, 0.0);
      gl.uniform1i(uMesh.uSelected, 0);
      gl.uniform1i(uMesh.uHasTex, 0);
      gl.bindVertexArray(shadowFloorObj.vao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, shadowFloorObj.ibo);
      gl.drawElements(gl.TRIANGLES, shadowFloorObj.iCount, gl.UNSIGNED_INT, 0);
    }
  }

  for (const m of state.meshes) {
    const mat = mats[m.material] || { color: "#b8c0cc", roughness: 0.55, metallic: 0.1, emissive: "#000000", emissive_intensity: 0, opacity: 1, uv_scale: [1, 1] };
    const modelMat = m.lastModelMat;
    const animOp = sampleClipTarget(activeClip, m.id, "opacity", state.animTime)?.[0]
      ?? sampleClipTarget(activeClip, `mat:${m.material}`, "opacity", state.animTime)?.[0];
    if (animOp !== undefined && animOp <= 0.01) continue;

    if (mat.vfx && vfxStacks[mat.vfx] && shadeIdx === 0) {
      vfxQueue.push({ m, mat, stack: vfxStacks[mat.vfx], modelMat, op: animOp ?? (mat.opacity ?? 1.0) });
      continue;
    }

    const rp = m.rigName ? rigPoses.get(m.rigName) : null;
    gl.uniform1i(uMesh.uSkinned, rp ? 1 : 0);
    if (rp) gl.uniformMatrix4fv(uMesh.uBoneMats, false, rp.skinFlat);

    gl.uniformMatrix4fv(uMesh.uModel, false, modelMat);
    gl.uniform3fv(uMesh.uColor, hexToRgb(mat.color));
    gl.uniform3fv(uMesh.uEmissive, hexToRgb(mat.emissive));
    const animEi = sampleClipTarget(activeClip, m.id, "intensity", state.animTime)?.[0]
      ?? sampleClipTarget(activeClip, m.id, "emissive", state.animTime)?.[0]
      ?? (mat.emissive_intensity || 0);
    gl.uniform1f(uMesh.uEmissiveInt, animEi);
    gl.uniform1f(uMesh.uRough, mat.roughness ?? 0.55);
    gl.uniform1f(uMesh.uMetal, mat.metallic ?? 0.1);
    const effOp = (mat.transmission || 0) > 0.05 ? Math.max(0.22, 1.0 - mat.transmission * 0.72) : (animOp ?? (mat.opacity ?? 1.0));
    gl.uniform1f(uMesh.uOpacity, effOp);
    gl.uniform2fv(uMesh.uUvScale, mat.uv_scale || [1, 1]);
    gl.uniform1i(uMesh.uShadeMode, shadeIdx);
    const matShade = mat.shade === "unlit" || mat.shade === "flat" || mat.shade === "pixel" ? 2 : (mat.shade === "toon" || mat.shade === "cel" ? 1 : 0);
    gl.uniform1i(uMesh.uMatShade, matShade);
    gl.uniform1f(uMesh.uOutlineWidth, 0.0);
    gl.uniform1i(uMesh.uSelected, m.id === state.selectedId ? 1 : 0);

    const tex = getMatTextures(mat);
    if (tex && shadeIdx === 0) {
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, tex.albedo);
      gl.uniform1i(uMesh.uAlbedoMap, 0);
      gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, tex.normal);
      gl.uniform1i(uMesh.uNormalMap, 1);
      gl.uniform1i(uMesh.uHasTex, 1);
    } else {
      gl.uniform1i(uMesh.uHasTex, 0);
    }

    gl.bindVertexArray(m.vao);
    if (shadeIdx === 2) {
      ensureWireIbo(m);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.wireIbo);
      gl.drawElements(gl.LINES, m.wireCount, gl.UNSIGNED_INT, 0);
    } else {
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ibo);
      gl.drawElements(gl.TRIANGLES, m.iCount, gl.UNSIGNED_INT, 0);
      if (shadeIdx === 0 && (mat.outline || 0) > 0.001) {
        gl.enable(gl.CULL_FACE);
        gl.cullFace(gl.FRONT);
        gl.uniform1i(uMesh.uMatShade, 3);
        gl.uniform1f(uMesh.uOutlineWidth, mat.outline);
        gl.drawElements(gl.TRIANGLES, m.iCount, gl.UNSIGNED_INT, 0);
        gl.disable(gl.CULL_FACE);
        gl.uniform1f(uMesh.uOutlineWidth, 0.0);
      }
    }
  }

  // 4. AAA Layered VFX Pass (Additive / Alpha, Depth-Tested, No Depth Write!)
  if (vfxQueue.length > 0) {
    gl.useProgram(progVfx);
    gl.uniformMatrix4fv(uVfx.uVP, false, vp);
    gl.depthMask(false);
    for (const item of vfxQueue) {
      const isAdd = (item.mat.blend || item.stack.blend) !== "alpha";
      gl.blendFunc(gl.SRC_ALPHA, isAdd ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA);
      const rp = item.m.rigName ? rigPoses.get(item.m.rigName) : null;
      gl.uniform1i(uVfx.uSkinned, rp ? 1 : 0);
      if (rp) gl.uniformMatrix4fv(uVfx.uBoneMats, false, rp.skinFlat);
      gl.uniformMatrix4fv(uVfx.uModel, false, item.modelMat);
      uploadVfxUniforms(item.stack, state.animTime, item.m.id === state.selectedId, eye, item.mat.fresnel || 0, item.op);
      gl.bindVertexArray(item.m.vao);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, item.m.ibo);
      gl.drawElements(gl.TRIANGLES, item.m.iCount, gl.UNSIGNED_INT, 0);
    }
    gl.depthMask(true);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  // 4B. Real-Time 3D Physics Particles Pass (Full parity: parent, curl, vortex, bounce, attractor, curves!)
  if (emitters.length > 0 && shadeIdx === 0) {
    gl.useProgram(progPart);
    gl.uniformMatrix4fv(uPart.uVP, false, vp);
    gl.uniform1f(uPart.uProjScale, h / Math.tan((camFov * Math.PI) / 360));
    gl.depthMask(false);
    gl.bindVertexArray(partVao);
    for (const em of emitters) {
      const pts = evalEmitterJS(em, state.animTime, rigPoses, objMap, activeClip);
      if (!pts.length) continue;
      gl.blendFunc(gl.SRC_ALPHA, em.blend === "alpha" ? gl.ONE_MINUS_SRC_ALPHA : gl.ONE);
      const pArr = new Float32Array(pts.length * 3), cArr = new Float32Array(pts.length * 4), sArr = new Float32Array(pts.length);
      for (let k = 0; k < pts.length; k++) {
        pArr[k*3] = pts[k].pos[0]; pArr[k*3+1] = pts[k].pos[1]; pArr[k*3+2] = pts[k].pos[2];
        cArr[k*4] = pts[k].col[0]; cArr[k*4+1] = pts[k].col[1]; cArr[k*4+2] = pts[k].col[2]; cArr[k*4+3] = pts[k].col[3];
        sArr[k] = pts[k].sz;
      }
      uploadDynBuf(partPosBuf, pArr);
      uploadDynBuf(partColBuf, cArr);
      uploadDynBuf(partSzBuf, sArr);
      gl.drawArrays(gl.POINTS, 0, pts.length);
    }
    gl.depthMask(true);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  // 4B-POST: Real-Time Half-Res HDR Emissive Bloom Pass!
  if (rt) {
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.bindVertexArray(postEmptyVao);
    // 1. Bright extract -> fboA
    gl.bindFramebuffer(gl.FRAMEBUFFER, rt.fboA);
    gl.viewport(0, 0, rt.bw, rt.bh);
    gl.useProgram(progBloomExt);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, rt.sceneTex);
    gl.uniform1i(uBloomExt.uScene, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    // 2. Separable blur x2 (H -> fboB, V -> fboA)
    gl.useProgram(progBloomBlur);
    for (let p = 0; p < 2; p++) {
      const sp = 1.0 + p * 1.4;
      gl.bindFramebuffer(gl.FRAMEBUFFER, rt.fboB);
      gl.bindTexture(gl.TEXTURE_2D, rt.texA);
      gl.uniform1i(uBloomBlur.uTex, 0);
      gl.uniform2f(uBloomBlur.uDir, sp / rt.bw, 0.0);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, rt.fboA);
      gl.bindTexture(gl.TEXTURE_2D, rt.texB);
      gl.uniform2f(uBloomBlur.uDir, 0.0, sp / rt.bh);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    // 3. Composite scene + bloom to default canvas
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, w, h);
    gl.useProgram(progBloomComp);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, rt.sceneTex);
    gl.uniform1i(uBloomComp.uScene, 0);
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, rt.texA);
    gl.uniform1i(uBloomComp.uBloom, 1);
    gl.uniform1f(uBloomComp.uBloomStrength, 0.88);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
  }

  // 4C. 3D Overlays: Collider Wireframes + Socket Crosshairs + Interactive RGB Transform Gizmo
  state.gizmoOrigin = null;
  if (state.showGizmos) {
    const gPos = [], gCol = [];
    const pushLine = (a, b, c) => { gPos.push(...a, ...b); gCol.push(...c, ...c); };
    const pushBox = (mn, mx, c) => {
      const [x0,y0,z0] = mn, [x1,y1,z1] = mx;
      pushLine([x0,y0,z0],[x1,y0,z0],c); pushLine([x1,y0,z0],[x1,y0,z1],c); pushLine([x1,y0,z1],[x0,y0,z1],c); pushLine([x0,y0,z1],[x0,y0,z0],c);
      pushLine([x0,y1,z0],[x1,y1,z0],c); pushLine([x1,y1,z0],[x1,y1,z1],c); pushLine([x1,y1,z1],[x0,y1,z1],c); pushLine([x0,y1,z1],[x0,y1,z0],c);
      pushLine([x0,y0,z0],[x0,y1,z0],c); pushLine([x1,y0,z0],[x1,y1,z0],c); pushLine([x1,y0,z1],[x1,y1,z1],c); pushLine([x0,y0,z1],[x0,y1,z1],c);
    };
    for (const m of state.meshes) {
      const o = objMap.get(m.id);
      if (o?.collider) {
        const col = o.collider === "hitbox" ? [1, 0.22, 0.22] : o.collider === "hurtbox" ? [1, 0.85, 0.15] : o.collider === "navmesh" ? [0.2, 0.65, 1] : [0.22, 0.95, 0.45];
        pushBox(m.aabbMin, m.aabbMax, col);
      }
      if (m.id === state.selectedId && o) {
        const pm = resolveObjectMatrix(m, o, objMap, activeClip, rigPoses, state.animTime);
        const orig = transformPoint(pm, 0, 0, 0);
        state.gizmoOrigin = orig;
        const L = 0.72;
        const ax = state.modal?.axis;
        pushLine(orig, [orig[0]+L, orig[1], orig[2]], ax === "x" ? [1, 0.95, 0.3] : [1, 0.25, 0.25]);
        pushLine(orig, [orig[0], orig[1]+L, orig[2]], ax === "y" ? [1, 0.95, 0.3] : [0.25, 1, 0.35]);
        pushLine(orig, [orig[0], orig[1], orig[2]+L], ax === "z" ? [1, 0.95, 0.3] : [0.25, 0.6, 1]);
      }
    }
    for (const sk of state.scene?.sockets || []) {
      let p = [...sk.pos];
      if (sk.parent && sk.parent.includes(":")) {
        const [rid, bn] = sk.parent.split(":");
        const rp = rigPoses.get(rid);
        if (rp && rp.idxMap.has(bn)) p = transformPoint(rp.worldPose[rp.idxMap.get(bn)], sk.pos[0], sk.pos[1], sk.pos[2]);
      } else if (sk.parent && objMap.has(sk.parent)) {
        const po = objMap.get(sk.parent);
        const pm = state.meshes.find((x) => x.id === po.id);
        if (pm) p = transformPoint(resolveObjectMatrix(pm, po, objMap, activeClip, rigPoses, state.animTime), sk.pos[0], sk.pos[1], sk.pos[2]);
      }
      const s = 0.16;
      pushLine(p, [p[0]+s, p[1], p[2]], [1, 0.3, 0.3]);
      pushLine(p, [p[0], p[1]+s, p[2]], [0.3, 1, 0.4]);
      pushLine(p, [p[0], p[1], p[2]+s], [0.3, 0.65, 1]);
    }
    if (gPos.length > 0) {
      gl.disable(gl.DEPTH_TEST);
      gl.useProgram(progGrid);
      gl.uniformMatrix4fv(uGrid.uVP, false, vp);
      gl.bindVertexArray(boneVao);
      uploadDynBuf(bonePosBuf, new Float32Array(gPos));
      uploadDynBuf(boneColBuf, new Float32Array(gCol));
      gl.drawArrays(gl.LINES, 0, gPos.length / 3);
      gl.enable(gl.DEPTH_TEST);
    }
  }

  // 5. X-Ray Skeleton Bone Overlay (+ Optional 3D Onion Skinning ghosts!)
  if (state.showBones && rigPoses.size > 0) {
    const bPos = [], bCol = [];
    const pushGhost = (rig, rp, col) => {
      for (let i = 0; i < rig.bones.length; i++) {
        const b = rig.bones[i], wm = rp.worldPose[i];
        if (!wm) continue;
        const hPt = transformPoint(wm, 0, 0, 0);
        const tPt = transformPoint(wm, b.tail[0] - b.head[0], b.tail[1] - b.head[1], b.tail[2] - b.head[2]);
        bPos.push(...hPt, ...tPt);
        bCol.push(...col, ...col);
      }
    };
    if (state.onionSkin && activeClip) {
      const prevT = (state.animTime - 0.12 + dur) % dur;
      const nextT = (state.animTime + 0.12) % dur;
      for (const rig of Object.values(state.scene?.rigs || {})) {
        pushGhost(rig, computeRigPose(rig, activeClip, prevT), [0.95, 0.28, 0.42]);
        pushGhost(rig, computeRigPose(rig, activeClip, nextT), [0.22, 0.92, 0.55]);
      }
    }
    for (const [rid, rig] of Object.entries(state.scene?.rigs || {})) {
      const rp = rigPoses.get(rid);
      if (!rp) continue;
      for (let i = 0; i < rig.bones.length; i++) {
        const b = rig.bones[i];
        const wm = rp.worldPose[i];
        if (!wm) continue;
        const hPt = transformPoint(wm, 0, 0, 0);
        const tLocal = [b.tail[0] - b.head[0], b.tail[1] - b.head[1], b.tail[2] - b.head[2]];
        const tPt = transformPoint(wm, tLocal[0], tLocal[1], tLocal[2]);
        const sel = rid === state.selectedRig && b.name === state.selectedBone;
        const col = sel ? [1.0, 0.55, 0.1] : [0.15, 0.92, 1.0];
        bPos.push(...hPt, ...tPt);
        bCol.push(...col, sel ? 1.0 : 0.95, sel ? 0.85 : 0.98, sel ? 0.2 : 0.45);
        // Cross tick at joint head
        const s = 0.032;
        bPos.push(hPt[0]-s, hPt[1], hPt[2], hPt[0]+s, hPt[1], hPt[2]);
        bPos.push(hPt[0], hPt[1]-s, hPt[2], hPt[0], hPt[1]+s, hPt[2]);
        bCol.push(...col, ...col, ...col, ...col);
      }
    }
    if (bPos.length > 0) {
      gl.disable(gl.DEPTH_TEST);
      gl.useProgram(progGrid);
      gl.uniformMatrix4fv(uGrid.uVP, false, vp);
      gl.bindVertexArray(boneVao);
      uploadDynBuf(bonePosBuf, new Float32Array(bPos));
      uploadDynBuf(boneColBuf, new Float32Array(bCol));
      gl.drawArrays(gl.LINES, 0, bPos.length / 3);
      gl.enable(gl.DEPTH_TEST);
    }
  }

  gl.bindVertexArray(null);
  requestAnimationFrame(renderFrame);
}
requestAnimationFrame(renderFrame);


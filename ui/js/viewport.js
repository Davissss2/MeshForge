// MeshForge Studio — Dynamic Buffers, Textures, Particles & Binary Mesh Loader
function uploadDynBuf(buf, typedArr) {
  gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  const cap = dynBufCap.get(buf) || 0;
  if (typedArr.byteLength <= cap) {
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, typedArr);
  } else {
    const allocBytes = Math.max(typedArr.byteLength, cap * 2, 1024);
    gl.bufferData(gl.ARRAY_BUFFER, allocBytes, gl.DYNAMIC_DRAW);
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, typedArr);
    dynBufCap.set(buf, allocBytes);
  }
}

const partVao = gl.createVertexArray();
const partPosBuf = gl.createBuffer();
const partColBuf = gl.createBuffer();
const partSzBuf = gl.createBuffer();
gl.bindVertexArray(partVao);
gl.bindBuffer(gl.ARRAY_BUFFER, partPosBuf); gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
gl.bindBuffer(gl.ARRAY_BUFFER, partColBuf); gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 4, gl.FLOAT, false, 0, 0);
gl.bindBuffer(gl.ARRAY_BUFFER, partSzBuf); gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 1, gl.FLOAT, false, 0, 0);
gl.bindVertexArray(null);

function hashU32(x) {
  x = (x ^ (x >>> 16)) >>> 0;
  x = Math.imul(x, 0x7feb352d) >>> 0;
  x = (x ^ (x >>> 15)) >>> 0;
  x = Math.imul(x, 0x846ca68b) >>> 0;
  x = (x ^ (x >>> 16)) >>> 0;
  return x / 4294967295;
}

function evalEmitterJS(em, t) {
  if (!em.enabled || !em.count || em.lifetime <= 0.01) return [];
  const c1 = hexToRgb(em.c1).map((v) => Math.pow(v, 2.2));
  const c2 = hexToRgb(em.c2).map((v) => Math.pow(v, 2.2));
  const out = [];
  const n = Math.min(256, em.count);
  for (let i = 0; i < n; i++) {
    const bs = (Math.imul(em.seed || 1, 977) + Math.imul(i, 131)) >>> 0;
    const r0 = hashU32(bs + 1), r1 = hashU32(bs + 2), r2 = hashU32(bs + 3), r3 = hashU32(bs + 4), r4 = hashU32(bs + 5);
    let age, cyc;
    if (em.interval > 0.001) {
      cyc = Math.max(0, Math.floor(t / em.interval));
      age = t - cyc * em.interval - r0 * 0.08 * em.lifetime;
      if (age < 0 || age > em.lifetime) continue;
    } else {
      const ph = t + r0 * em.lifetime;
      cyc = Math.max(0, Math.floor(ph / em.lifetime));
      age = ph - cyc * em.lifetime;
    }
    const u = Math.max(0, Math.min(1, age / em.lifetime));
    const s2 = (bs + Math.imul(cyc, 1931)) >>> 0;
    const ang = hashU32(s2 + 11) * Math.PI * 2;
    const el = hashU32(s2 + 17);
    const spd = em.speed * (0.65 + 0.7 * r3);
    let sx = 0, sy = 0, sz = 0;
    if (em.shape === "ring") { sx = Math.cos(ang) * em.radius; sz = Math.sin(ang) * em.radius; }
    else if (em.shape === "sphere") { const rad = em.radius * Math.cbrt(r1), phi = Math.acos(2 * r2 - 1); sx = rad * Math.sin(phi) * Math.cos(ang); sy = rad * Math.cos(phi); sz = rad * Math.sin(phi) * Math.sin(ang); }
    else if (em.shape === "cone") { const rad = em.radius * Math.sqrt(r1); sx = Math.cos(ang) * rad; sz = Math.sin(ang) * rad; }
    const spr = Math.max(0, Math.min(Math.PI, (em.spread_deg || 45) * Math.PI / 180));
    const ct = 1 + (Math.cos(spr) - 1) * el;
    const st = Math.sqrt(Math.max(0, 1 - ct * ct));
    const dt = age * (1 - 0.14 * u);
    const px = em.pos[0] + sx + st * Math.cos(ang) * spd * dt;
    const py = Math.max(0.02, em.pos[1] + sy + ct * spd * dt + 0.5 * em.gravity * age * age);
    const pz = em.pos[2] + sz + st * Math.sin(ang) * spd * dt;
    const alpha = Math.min(1, u / 0.12) * Math.min(1, (1 - u) / 0.35) * (0.75 + 0.25 * r4);
    const szv = Math.max(0.01, em.size_start + (em.size_end - em.size_start) * u);
    const inten = em.intensity || 2.5;
    out.push({ pos: [px, py, pz], sz: szv, col: [(c1[0]+(c2[0]-c1[0])*u)*inten, (c1[1]+(c2[1]-c1[1])*u)*inten, (c1[2]+(c2[2]-c1[2])*u)*inten, alpha] });
  }
  return out;
}

function buildGridVao() {
  const pos = [], col = [];
  const N = 12;
  for (let i = -N; i <= N; i++) {
    if (i === 0) {
      pos.push(-N, 0.001, 0, N, 0.001, 0); col.push(0.85, 0.25, 0.25, 0.85, 0.25, 0.25);
      pos.push(0, 0.001, -N, 0, 0.001, N); col.push(0.25, 0.52, 0.92, 0.25, 0.52, 0.92);
    } else {
      const c = i % 4 === 0 ? [0.34, 0.37, 0.42] : [0.22, 0.24, 0.28];
      pos.push(-N, 0, i, N, 0, i); col.push(...c, ...c);
      pos.push(i, 0, -N, i, 0, N); col.push(...c, ...c);
    }
  }
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  const bp = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, bp); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(pos), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
  const bc = gl.createBuffer();
  gl.bindBuffer(gl.ARRAY_BUFFER, bc); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(col), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);
  gl.bindVertexArray(null);
  return { vao, count: pos.length / 3 };
}
const gridObj = buildGridVao();

function buildShadowFloorVao() {
  const s = 12;
  const pos = new Float32Array([-s,-0.003,-s, s,-0.003,-s, s,-0.003,s, -s,-0.003,s]);
  const nrm = new Float32Array([0,1,0, 0,1,0, 0,1,0, 0,1,0]);
  const uv = new Float32Array([0,0, 1,0, 1,1, 0,1]);
  const idx = new Uint32Array([0,2,1, 0,3,2]);
  const vao = gl.createVertexArray();
  gl.bindVertexArray(vao);
  const bp = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, bp); gl.bufferData(gl.ARRAY_BUFFER, pos, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
  const bn = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, bn); gl.bufferData(gl.ARRAY_BUFFER, nrm, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);
  const bu = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, bu); gl.bufferData(gl.ARRAY_BUFFER, uv, gl.STATIC_DRAW);
  gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 0, 0);
  gl.disableVertexAttribArray(3); gl.vertexAttrib4f(3, 0, 0, 0, 0);
  gl.disableVertexAttribArray(4); gl.vertexAttrib4f(4, 1, 0, 0, 0);
  const bi = gl.createBuffer(); gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, bi); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
  gl.bindVertexArray(null);
  return { vao, ibo: bi, iCount: 6 };
}
const shadowFloorObj = buildShadowFloorVao();

// Dynamic X-Ray Skeleton Line Buffer
const boneVao = gl.createVertexArray();
const bonePosBuf = gl.createBuffer();
const boneColBuf = gl.createBuffer();
gl.bindVertexArray(boneVao);
gl.bindBuffer(gl.ARRAY_BUFFER, bonePosBuf);
gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
gl.bindBuffer(gl.ARRAY_BUFFER, boneColBuf);
gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);
gl.bindVertexArray(null);

function loadGlTexture(url, nearest = false) {
  const tex = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, tex);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([180, 180, 180, 255]));
  const img = new Image();
  img.onload = () => {
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    if (nearest) {
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    } else {
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    }
  };
  img.src = url;
  return tex;
}

function recipeToStr(r) {
  if (!r) return "";
  if (r.kind === "px") return `px:${r.data || ""}`;
  return `${r.kind}:${r.c1},${r.c2},s=${r.scale},b=${r.bump},seed=${r.seed},res=${r.res || 256}${r.nearest ? ",filter=nearest" : ""}`;
}

function getMatTextures(mat) {
  if (!mat || !mat.texture) return null;
  const key = recipeToStr(mat.texture);
  const isNearest = !!mat.texture.nearest || mat.texture.kind === "px";
  if (!state.texCache.has(key)) {
    if (state.texCache.size >= 48) {
      const oldestKey = state.texCache.keys().next().value;
      const old = state.texCache.get(oldestKey);
      if (old) {
        gl.deleteTexture(old.albedo);
        gl.deleteTexture(old.normal);
      }
      state.texCache.delete(oldestKey);
    }
    const enc = encodeURIComponent(key);
    state.texCache.set(key, {
      albedo: loadGlTexture(`/api/tex?r=${enc}&map=albedo`, isNearest),
      normal: loadGlTexture(`/api/tex?r=${enc}&map=normal`, isNearest),
    });
  }
  return state.texCache.get(key);
}

function ensureWireIbo(m) {
  if (m.wireIbo || !m.rawIdx) return;
  const idx = m.rawIdx;
  const iCount = m.iCount;
  const wire = new Uint32Array(iCount * 2);
  for (let t = 0, w = 0; t < iCount; t += 3) {
    wire[w++] = idx[t]; wire[w++] = idx[t + 1];
    wire[w++] = idx[t + 1]; wire[w++] = idx[t + 2];
    wire[w++] = idx[t + 2]; wire[w++] = idx[t];
  }
  m.wireIbo = gl.createBuffer();
  gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.wireIbo);
  gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, wire, gl.STATIC_DRAW);
  m.wireCount = wire.length;
  m.rawIdx = null;
}

function uploadBinaryMeshes(buf) {
  for (const m of state.meshes) {
    gl.deleteVertexArray(m.vao);
    gl.deleteBuffer(m.vboPos); gl.deleteBuffer(m.vboNorm); gl.deleteBuffer(m.vboUv);
    if (m.vboJoints) gl.deleteBuffer(m.vboJoints);
    if (m.vboWeights) gl.deleteBuffer(m.vboWeights);
    gl.deleteBuffer(m.ibo); if (m.wireIbo) gl.deleteBuffer(m.wireIbo);
  }
  state.meshes = [];

  const dv = new DataView(buf);
  const bytes = new Uint8Array(buf);
  const td = new TextDecoder();
  let off = 4;
  const count = dv.getUint32(off, true); off += 4;
  let totalVerts = 0, totalTris = 0;

  for (let i = 0; i < count; i++) {
    const idLen = dv.getUint32(off, true); off += 4;
    const id = td.decode(bytes.subarray(off, off + idLen)); off += idLen;
    const matLen = dv.getUint32(off, true); off += 4;
    const material = td.decode(bytes.subarray(off, off + matLen)); off += matLen;
    const rigLen = dv.getUint32(off, true); off += 4;
    const rigName = rigLen > 0 ? td.decode(bytes.subarray(off, off + rigLen)) : ""; off += rigLen;
    while (off % 4 !== 0) off++;

    const worldMat = new Float32Array(buf, off, 16); off += 64;
    const vCount = dv.getUint32(off, true); off += 4;
    const iCount = dv.getUint32(off, true); off += 4;

    const pos = new Float32Array(buf, off, vCount * 3); off += vCount * 12;
    const norm = new Float32Array(buf, off, vCount * 3); off += vCount * 12;
    const uv = new Float32Array(buf, off, vCount * 2); off += vCount * 8;
    const idx = new Uint32Array(buf, off, iCount); off += iCount * 4;

    let joints = null, weights = null;
    if (rigLen > 0) {
      joints = new Uint8Array(buf, off, vCount * 4); off += vCount * 4;
      weights = new Float32Array(buf, off, vCount * 4); off += vCount * 16;
    }

    const mn = [1e9, 1e9, 1e9], mx = [-1e9, -1e9, -1e9];
    const lmn = [1e9, 1e9, 1e9], lmx = [-1e9, -1e9, -1e9];
    for (let k = 0; k < vCount; k++) {
      const lx = pos[k * 3], ly = pos[k * 3 + 1], lz = pos[k * 3 + 2];
      if (lx < lmn[0]) lmn[0] = lx; if (lx > lmx[0]) lmx[0] = lx;
      if (ly < lmn[1]) lmn[1] = ly; if (ly > lmx[1]) lmx[1] = ly;
      if (lz < lmn[2]) lmn[2] = lz; if (lz > lmx[2]) lmx[2] = lz;
      const wp = transformPoint(worldMat, lx, ly, lz);
      for (let a = 0; a < 3; a++) {
        if (wp[a] < mn[a]) mn[a] = wp[a];
        if (wp[a] > mx[a]) mx[a] = wp[a];
      }
    }

    totalVerts += vCount;
    totalTris += Math.floor(iCount / 3);

    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const vboPos = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vboPos); gl.bufferData(gl.ARRAY_BUFFER, pos, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);

    const vboNorm = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vboNorm); gl.bufferData(gl.ARRAY_BUFFER, norm, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);

    const vboUv = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, vboUv); gl.bufferData(gl.ARRAY_BUFFER, uv, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(2); gl.vertexAttribPointer(2, 2, gl.FLOAT, false, 0, 0);

    let vboJoints = null, vboWeights = null;
    if (joints && weights) {
      vboJoints = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vboJoints); gl.bufferData(gl.ARRAY_BUFFER, joints, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(3); gl.vertexAttribPointer(3, 4, gl.UNSIGNED_BYTE, false, 0, 0);
      vboWeights = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vboWeights); gl.bufferData(gl.ARRAY_BUFFER, weights, gl.STATIC_DRAW);
      gl.enableVertexAttribArray(4); gl.vertexAttribPointer(4, 4, gl.FLOAT, false, 0, 0);
    } else {
      gl.disableVertexAttribArray(3); gl.vertexAttrib4f(3, 0, 0, 0, 0);
      gl.disableVertexAttribArray(4); gl.vertexAttrib4f(4, 1, 0, 0, 0);
    }

    const ibo = gl.createBuffer();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    gl.bindVertexArray(null);

    const wmCopy = new Float32Array(worldMat);
    state.meshes.push({
      id, material, rigName, worldMat: wmCopy, lastModelMat: wmCopy,
      aabbMin: mn, aabbMax: mx, localMin: lmn, localMax: lmx,
      vao, vboPos, vboNorm, vboUv, vboJoints, vboWeights, ibo,
      wireIbo: null, rawPos: new Float32Array(pos), rawIdx: new Uint32Array(idx), iCount, wireCount: 0,
    });
  }
  const stEl = $("statsText");
  stEl.textContent = `Objects: ${count} | Verts: ${totalVerts} | Tris: ${totalTris}${totalTris > 20000 ? " (>20k Roblox)" : ""}`;
  stEl.style.color = totalTris > 20000 ? "#f43f5e" : (totalTris > 12000 ? "#f59e0b" : "");
}

function envColors(env) {
  switch (env) {
    case "sunset": return { bg: [0.16, 0.14, 0.24], top: [0.35, 0.28, 0.55], bot: [0.95, 0.5, 0.3] };
    case "night":  return { bg: [0.05, 0.07, 0.12], top: [0.1, 0.15, 0.28], bot: [0.15, 0.2, 0.35] };
    case "day":    return { bg: [0.22, 0.42, 0.66], top: [0.45, 0.72, 0.98], bot: [0.78, 0.88, 0.96] };
    case "neon":   return { bg: [0.06, 0.05, 0.11], top: [0.22, 0.08, 0.45], bot: [0.06, 0.42, 0.55] };
    case "clay":   return { bg: [0.2, 0.2, 0.22], top: [0.45, 0.45, 0.48], bot: [0.35, 0.35, 0.38] };
    default:       return { bg: [0.13, 0.14, 0.17], top: [0.32, 0.36, 0.44], bot: [0.26, 0.28, 0.33] };
  }
}

const PAT_MAP = { fbm:0, noise:0, voronoi:1, cells:1, ridged:2, lightning:2, ring:3, shockwave:3, radial:4, glow:4, slash:5, arc:5, swirl:6, vortex:6, flames:7, fire:7, sparks:8, stars:8, hex:9, rune:9, scanline:10, gradient:11 };
const BLEND_MAP = { add:0, alpha:1, over:1, mul:2, mask:2, screen:3, erode:4, sub:4, distort:5 };

const vfxPatScratch = new Int32Array(8), vfxBlScratch = new Int32Array(8);
const vfxC1Scratch = new Float32Array(24), vfxC2Scratch = new Float32Array(24);
const vfxSpScratch = new Float32Array(32), vfxRpwScratch = new Float32Array(32);
const vfxTenvScratch = new Float32Array(32), vfxEioScratch = new Float32Array(32);
const lightPosScratch = new Float32Array(24), lightColScratch = new Float32Array(24);

function uploadVfxUniforms(stack, t, selected) {
  const layers = (stack.layers || []).filter((l) => l.enabled !== false).slice(0, 8);
  const n = layers.length;
  vfxPatScratch.fill(0); vfxBlScratch.fill(0);
  for (let i = 0; i < n; i++) {
    const l = layers[i];
    vfxPatScratch[i] = PAT_MAP[l.pattern] ?? 0;
    vfxBlScratch[i] = BLEND_MAP[l.blend] ?? 0;
    const rgb1 = hexToRgb(l.c1), rgb2 = hexToRgb(l.c2);
    vfxC1Scratch[i*3] = rgb1[0]; vfxC1Scratch[i*3+1] = rgb1[1]; vfxC1Scratch[i*3+2] = rgb1[2];
    vfxC2Scratch[i*3] = rgb2[0]; vfxC2Scratch[i*3+1] = rgb2[1]; vfxC2Scratch[i*3+2] = rgb2[2];
    vfxSpScratch[i*4] = l.scale?.[0] ?? 3; vfxSpScratch[i*4+1] = l.scale?.[1] ?? 3; vfxSpScratch[i*4+2] = l.pan?.[0] ?? 0; vfxSpScratch[i*4+3] = l.pan?.[1] ?? 0;
    vfxRpwScratch[i*4] = l.rot ?? 0; vfxRpwScratch[i*4+1] = l.polar ? 1 : 0; vfxRpwScratch[i*4+2] = l.warp ?? 0; vfxRpwScratch[i*4+3] = l.seed ?? 1;
    vfxTenvScratch[i*4] = l.start ?? 0; vfxTenvScratch[i*4+1] = l.dur ?? 0; vfxTenvScratch[i*4+2] = l.interval ?? 0; vfxTenvScratch[i*4+3] = 0;
    vfxEioScratch[i*4] = l.erode ?? 0; vfxEioScratch[i*4+1] = l.edge_glow ?? 0; vfxEioScratch[i*4+2] = l.intensity ?? 2.0; vfxEioScratch[i*4+3] = l.opacity ?? 1.0;
  }
  gl.uniform1f(uVfx.uTime, t);
  gl.uniform1f(uVfx.uStackDur, stack.duration || 2.4);
  gl.uniform1i(uVfx.uLayerCount, n);
  gl.uniform1iv(uVfx.uPat, vfxPatScratch);
  gl.uniform1iv(uVfx.uBlend, vfxBlScratch);
  gl.uniform3fv(uVfx.uC1, vfxC1Scratch);
  gl.uniform3fv(uVfx.uC2, vfxC2Scratch);
  gl.uniform4fv(uVfx.uScalePan, vfxSpScratch);
  gl.uniform4fv(uVfx.uRpwSeed, vfxRpwScratch);
  gl.uniform4fv(uVfx.uTimeEnv, vfxTenvScratch);
  gl.uniform4fv(uVfx.uEio, vfxEioScratch);
  gl.uniform1i(uVfx.uSelected, selected ? 1 : 0);
}

function resolveObjectMatrix(m, obj, objMap, clip, rigPoses, t) {
  if (state.modal && m.id === state.selectedId) {
    return fromTRS(state.modal.curPos, state.modal.curRot, state.modal.curScale);
  }
  if (!obj || m.rigName) return m.worldMat;
  // Build parent chain with keyframe + legacy anim + rig_attach support
  const chain = [];
  let cur = obj;
  for (let g = 0; g < 16 && cur; g++) {
    chain.push(cur);
    cur = cur.parent ? objMap.get(cur.parent) : null;
  }
  let mat = identMat4();
  const root = chain[chain.length - 1];
  if (root?.rig_attach) {
    const [rid, bname] = root.rig_attach.split(":");
    const rp = rigPoses.get(rid);
    if (rp && rp.idxMap.has(bname)) {
      mat = rp.worldPose[rp.idxMap.get(bname)];
    }
  }
  for (let i = chain.length - 1; i >= 0; i--) {
    const o = chain[i];
    let pos = [...(sampleClipTarget(clip, o.id, "pos", t) || o.pos)];
    let rot = [...(sampleClipTarget(clip, o.id, "rot", t) || o.rot)];
    const scl = sampleClipTarget(clip, o.id, "scale", t) || o.scale;
    if (o.anim) {
      const at = t * (o.anim.speed || 1);
      pos[1] += Math.sin(at * 2.5) * (o.anim.bob || 0);
      rot[0] += (o.anim.rx || 0) * at;
      rot[1] += (o.anim.ry || 0) * at;
      rot[2] += (o.anim.rz || 0) * at;
    }
    mat = mulMat4(mat, fromTRS(pos, rot, scl));
  }
  return mat;
}


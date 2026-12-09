// AIBlend Pro — Zero-Dependency Native WebGL2 PBR Viewport
// Features: 3D Click Picking, Blender G/R/S (+ X/Y/Z) Modal Transforms, 6 Dynamic Lights, Live Animation, SSE Sync
(() => {
  const $ = (id) => document.getElementById(id);

  const state = {
    scene: null,
    dsl: "",
    summary: "",
    spec: "",
    meshes: [],
    selectedId: null,
    shadeMode: "pbr",
    turntable: false,
    playing: true,
    animTime: 0,
    cam: { yaw: 0.72, pitch: 0.45, dist: 6.2, target: [0, 1.1, 0], fov: 45 },
    lastVP: null,
    lastEye: [4, 3, 5],
    texCache: new Map(),
    objCounter: 1,
    matCounter: 1,
    modal: null, // { mode: 'G'|'R'|'S', axis: null|'x'|'y'|'z', startX, startY, origPos, origRot, origScale, curPos, curRot, curScale }
  };

  // --- Matrix & Ray Math ---
  function perspective(fovDeg, aspect, near, far) {
    const f = 1 / Math.tan((fovDeg * Math.PI) / 360);
    const nf = 1 / (near - far);
    return new Float32Array([
      f / aspect, 0, 0, 0,
      0, f, 0, 0,
      0, 0, (far + near) * nf, -1,
      0, 0, 2 * far * near * nf, 0,
    ]);
  }

  function lookAt(eye, target, up) {
    let zx = eye[0] - target[0], zy = eye[1] - target[1], zz = eye[2] - target[2];
    const zl = Math.hypot(zx, zy, zz) || 1;
    zx /= zl; zy /= zl; zz /= zl;
    let xx = up[1] * zz - up[2] * zy, xy = up[2] * zx - up[0] * zz, xz = up[0] * zy - up[1] * zx;
    const xl = Math.hypot(xx, xy, xz) || 1;
    xx /= xl; xy /= xl; xz /= xl;
    const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
    return new Float32Array([
      xx, yx, zx, 0,
      xy, yy, zy, 0,
      xz, yz, zz, 0,
      -(xx * eye[0] + xy * eye[1] + xz * eye[2]),
      -(yx * eye[0] + yy * eye[1] + yz * eye[2]),
      -(zx * eye[0] + zy * eye[1] + zz * eye[2]),
      1,
    ]);
  }

  function mulMat4(a, b) {
    const out = new Float32Array(16);
    for (let c = 0; c < 4; c++) {
      for (let r = 0; r < 4; r++) {
        out[c * 4 + r] =
          a[0 * 4 + r] * b[c * 4 + 0] +
          a[1 * 4 + r] * b[c * 4 + 1] +
          a[2 * 4 + r] * b[c * 4 + 2] +
          a[3 * 4 + r] * b[c * 4 + 3];
      }
    }
    return out;
  }

  function fromTRS(pos, rotDeg, scale) {
    const rx = (rotDeg[0] * Math.PI) / 180, ry = (rotDeg[1] * Math.PI) / 180, rz = (rotDeg[2] * Math.PI) / 180;
    const sx = Math.sin(rx), cx = Math.cos(rx), sy = Math.sin(ry), cy = Math.cos(ry), sz = Math.sin(rz), cz = Math.cos(rz);
    const m00 = cy * cz, m01 = sx * sy * cz - cx * sz, m02 = cx * sy * cz + sx * sz;
    const m10 = cy * sz, m11 = sx * sy * sz + cx * cz, m12 = cx * sy * sz - sx * cz;
    const m20 = -sy, m21 = sx * cy, m22 = cx * cy;
    return new Float32Array([
      m00 * scale[0], m10 * scale[0], m20 * scale[0], 0,
      m01 * scale[1], m11 * scale[1], m21 * scale[1], 0,
      m02 * scale[2], m12 * scale[2], m22 * scale[2], 0,
      pos[0], pos[1], pos[2], 1,
    ]);
  }

  function transformPoint(m, x, y, z) {
    return [
      m[0] * x + m[4] * y + m[8] * z + m[12],
      m[1] * x + m[5] * y + m[9] * z + m[13],
      m[2] * x + m[6] * y + m[10] * z + m[14],
    ];
  }

  function invertMat4(m) {
    const inv = new Float32Array(16);
    inv[0] = m[5]*m[10]*m[15] - m[5]*m[11]*m[14] - m[9]*m[6]*m[15] + m[9]*m[7]*m[14] + m[13]*m[6]*m[11] - m[13]*m[7]*m[10];
    inv[4] = -m[4]*m[10]*m[15] + m[4]*m[11]*m[14] + m[8]*m[6]*m[15] - m[8]*m[7]*m[14] - m[12]*m[6]*m[11] + m[12]*m[7]*m[10];
    inv[8] = m[4]*m[9]*m[15] - m[4]*m[11]*m[13] - m[8]*m[5]*m[15] + m[8]*m[7]*m[13] + m[12]*m[5]*m[11] - m[12]*m[7]*m[9];
    inv[12] = -m[4]*m[9]*m[14] + m[4]*m[10]*m[13] + m[8]*m[5]*m[14] - m[8]*m[6]*m[13] - m[12]*m[5]*m[10] + m[12]*m[6]*m[9];
    inv[1] = -m[1]*m[10]*m[15] + m[1]*m[11]*m[14] + m[9]*m[2]*m[15] - m[9]*m[3]*m[14] - m[13]*m[2]*m[11] + m[13]*m[3]*m[10];
    inv[5] = m[0]*m[10]*m[15] - m[0]*m[11]*m[14] - m[8]*m[2]*m[15] + m[8]*m[3]*m[14] + m[12]*m[2]*m[11] - m[12]*m[3]*m[10];
    inv[9] = -m[0]*m[9]*m[15] + m[0]*m[11]*m[13] + m[8]*m[1]*m[15] - m[8]*m[3]*m[13] - m[12]*m[1]*m[11] + m[12]*m[3]*m[9];
    inv[13] = m[0]*m[9]*m[14] - m[0]*m[10]*m[13] - m[8]*m[1]*m[14] + m[8]*m[2]*m[13] + m[12]*m[1]*m[10] - m[12]*m[2]*m[9];
    inv[2] = m[1]*m[6]*m[15] - m[1]*m[7]*m[14] - m[5]*m[2]*m[15] + m[5]*m[3]*m[14] + m[13]*m[2]*m[7] - m[13]*m[3]*m[6];
    inv[6] = -m[0]*m[6]*m[15] + m[0]*m[7]*m[14] + m[4]*m[2]*m[15] - m[4]*m[3]*m[14] - m[12]*m[2]*m[7] + m[12]*m[3]*m[6];
    inv[10] = m[0]*m[5]*m[15] - m[0]*m[7]*m[13] - m[4]*m[1]*m[15] + m[4]*m[3]*m[13] + m[12]*m[1]*m[7] - m[12]*m[3]*m[5];
    inv[14] = -m[0]*m[5]*m[14] + m[0]*m[6]*m[13] + m[4]*m[1]*m[14] - m[4]*m[2]*m[13] - m[12]*m[1]*m[6] + m[12]*m[2]*m[5];
    inv[3] = -m[1]*m[6]*m[11] + m[1]*m[7]*m[10] + m[5]*m[2]*m[11] - m[5]*m[3]*m[10] - m[9]*m[2]*m[7] + m[9]*m[3]*m[6];
    inv[7] = m[0]*m[6]*m[11] - m[0]*m[7]*m[10] - m[4]*m[2]*m[11] + m[4]*m[3]*m[10] + m[8]*m[2]*m[7] - m[8]*m[3]*m[6];
    inv[11] = -m[0]*m[5]*m[11] + m[0]*m[7]*m[9] + m[4]*m[1]*m[11] - m[4]*m[3]*m[9] - m[8]*m[1]*m[7] + m[8]*m[3]*m[5];
    inv[15] = m[0]*m[5]*m[10] - m[0]*m[6]*m[9] - m[4]*m[1]*m[10] + m[4]*m[2]*m[9] + m[8]*m[1]*m[6] - m[8]*m[2]*m[5];
    const det = m[0]*inv[0] + m[1]*inv[4] + m[2]*inv[8] + m[3]*inv[12];
    if (Math.abs(det) < 1e-8) return null;
    for (let i = 0; i < 16; i++) inv[i] /= det;
    return inv;
  }

  function rayAABB(orig, dir, mn, mx) {
    let tmin = -1e9, tmax = 1e9;
    for (let i = 0; i < 3; i++) {
      if (Math.abs(dir[i]) < 1e-7) {
        if (orig[i] < mn[i] || orig[i] > mx[i]) return null;
      } else {
        let t1 = (mn[i] - orig[i]) / dir[i];
        let t2 = (mx[i] - orig[i]) / dir[i];
        if (t1 > t2) [t1, t2] = [t2, t1];
        tmin = Math.max(tmin, t1);
        tmax = Math.min(tmax, t2);
        if (tmin > tmax) return null;
      }
    }
    return tmax >= 0 ? Math.max(0, tmin) : null;
  }

  function hexToRgb(hex) {
    let h = (hex || "#cccccc").replace("#", "");
    if (h.length === 3) h = h[0] + h[0] + h[1] + h[1] + h[2] + h[2];
    const n = parseInt(h, 16) || 0xcccccc;
    return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255];
  }

  // --- WebGL2 Setup ---
  const canvas = $("glCanvas");
  const gl = canvas.getContext("webgl2", { antialias: true, preserveDrawingBuffer: true });
  if (!gl) { $("dslLog").textContent = "WebGL2 not supported."; return; }

  function compileShader(type, src) {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s));
    return s;
  }
  function makeProgram(vs, fs) {
    const p = gl.createProgram();
    gl.attachShader(p, compileShader(gl.VERTEX_SHADER, vs));
    gl.attachShader(p, compileShader(gl.FRAGMENT_SHADER, fs));
    gl.linkProgram(p);
    return p;
  }

  const meshVS = `#version 300 es
  precision highp float;
  layout(location=0) in vec3 aPos;
  layout(location=1) in vec3 aNorm;
  layout(location=2) in vec2 aUv;
  uniform mat4 uVP;
  uniform mat4 uModel;
  out vec3 vWorldPos;
  out vec3 vNorm;
  out vec2 vUv;
  void main() {
    vec4 wp = uModel * vec4(aPos, 1.0);
    vWorldPos = wp.xyz;
    vNorm = normalize(mat3(uModel) * aNorm);
    vUv = aUv;
    gl_Position = uVP * wp;
  }`;

  const meshFS = `#version 300 es
  precision highp float;
  in vec3 vWorldPos;
  in vec3 vNorm;
  in vec2 vUv;
  uniform vec3 uCamPos;
  uniform vec3 uColor;
  uniform vec3 uEmissive;
  uniform float uEmissiveInt;
  uniform float uRough;
  uniform float uMetal;
  uniform float uOpacity;
  uniform int uHasTex;
  uniform sampler2D uAlbedoMap;
  uniform sampler2D uNormalMap;
  uniform vec2 uUvScale;
  uniform int uShadeMode;
  uniform int uSelected;
  uniform vec3 uSkyTop;
  uniform vec3 uSkyBot;
  uniform int uLightCount;
  uniform vec4 uLightPos[6];  // xyz, w=1 dir / 0 point
  uniform vec4 uLightCol[6];  // rgb, w=intensity
  out vec4 fragColor;

  void main() {
    if (uShadeMode == 2) {
      fragColor = vec4(uSelected == 1 ? vec3(1.0, 0.62, 0.15) : vec3(0.45, 0.78, 0.95), 1.0);
      return;
    }
    vec3 N = normalize(vNorm);
    if (!gl_FrontFacing) N = -N;
    if (uShadeMode == 3) { fragColor = vec4(N * 0.5 + 0.5, 1.0); return; }

    vec2 uv = vUv * uUvScale;
    vec3 albedo = uColor;
    if (uShadeMode == 1) {
      albedo = vec3(0.76, 0.74, 0.72);
    } else if (uHasTex == 1) {
      albedo = texture(uAlbedoMap, uv).rgb;
      vec3 nm = texture(uNormalMap, uv).rgb * 2.0 - 1.0;
      vec3 up = abs(N.y) < 0.99 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
      vec3 T = normalize(cross(up, N));
      vec3 B = cross(N, T);
      N = normalize(N + (T * nm.x + B * nm.y) * 0.55);
    }

    vec3 V = normalize(uCamPos - vWorldPos);
    float rough = uShadeMode == 1 ? 0.62 : clamp(uRough, 0.05, 1.0);
    float metal = uShadeMode == 1 ? 0.04 : clamp(uMetal, 0.0, 1.0);
    albedo = pow(max(albedo, vec3(0.0)), vec3(2.2));
    float ndv = max(dot(N, V), 0.001);
    vec3 R = reflect(-V, N);
    vec3 F0 = mix(vec3(0.04), albedo, metal);

    // Studio IBL approximation
    float hemi = N.y * 0.5 + 0.5;
    vec3 envDiff = mix(uSkyBot * 0.25, uSkyTop * 0.75 + 0.18, hemi);
    float specLobe = pow(max(dot(R, normalize(vec3(0.55, 0.72, 0.42))), 0.0), mix(36.0, 2.5, rough));
    vec3 envSpec = mix(uSkyBot * 0.4, uSkyTop * 0.9, clamp(R.y * 0.5 + 0.5, 0.0, 1.0)) + vec3(1.8, 1.7, 1.55) * specLobe * mix(1.0, 0.25, rough);
    vec3 F_ibl = F0 + (max(vec3(1.0 - rough), F0) - F0) * pow(1.0 - ndv, 5.0);
    vec3 col = (vec3(1.0) - F_ibl) * (1.0 - metal) * albedo * envDiff + F_ibl * envSpec * mix(1.0, 0.3, rough);

    float a = max(rough * rough, 0.003);
    float a2 = a * a;
    float kG = (rough + 1.0) * (rough + 1.0) * 0.125;

    for (int i = 0; i < 6; i++) {
      if (i >= uLightCount) break;
      vec3 lp = uLightPos[i].xyz;
      vec3 L;
      float atten = uLightCol[i].w * 2.2;
      if (uLightPos[i].w > 0.5) { L = normalize(lp); }
      else { vec3 dv = lp - vWorldPos; L = normalize(dv); atten /= (1.0 + dot(dv, dv) * 0.14); }
      float ndl = max(dot(N, L), 0.0);
      if (ndl <= 0.0) continue;
      vec3 H = normalize(L + V);
      float ndh = max(dot(N, H), 0.0);
      float hdv = max(dot(H, V), 0.0);
      float denom = ndh * ndh * (a2 - 1.0) + 1.0;
      float D = a2 / max(3.14159 * denom * denom, 0.0001);
      float G = (ndv / (ndv * (1.0 - kG) + kG)) * (ndl / (ndl * (1.0 - kG) + kG));
      vec3 F = F0 + (vec3(1.0) - F0) * pow(1.0 - hdv, 5.0);
      vec3 spec = (D * G * F) / max(4.0 * ndv * ndl, 0.001);
      vec3 kD = (vec3(1.0) - F) * (1.0 - metal);
      col += (kD * albedo / 3.14159 + spec) * pow(uLightCol[i].rgb, vec3(2.2)) * atten * ndl;
    }

    if (uShadeMode == 0) col += pow(uEmissive, vec3(2.2)) * uEmissiveInt * 2.2;
    if (uSelected == 1) col += vec3(1.0, 0.45, 0.05) * (0.14 + pow(1.0 - ndv, 3.0) * 0.6);

    // ACES Filmic Tone Mapping + Gamma
    col *= 1.1;
    col = clamp((col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
    col = pow(col, vec3(1.0 / 2.2));
    fragColor = vec4(col, uOpacity);
  }`;

  const gridVS = `#version 300 es
  precision highp float;
  layout(location=0) in vec3 aPos;
  layout(location=1) in vec3 aCol;
  uniform mat4 uVP;
  out vec3 vCol;
  void main() { vCol = aCol; gl_Position = uVP * vec4(aPos, 1.0); }`;
  const gridFS = `#version 300 es
  precision highp float;
  in vec3 vCol;
  out vec4 fragColor;
  void main() { fragColor = vec4(vCol, 0.85); }`;

  const progMesh = makeProgram(meshVS, meshFS);
  const progGrid = makeProgram(gridVS, gridFS);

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
    gl.bindBuffer(gl.ARRAY_BUFFER, bp);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(pos), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    const bc = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, bc);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(col), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(1); gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);
    gl.bindVertexArray(null);
    return { vao, count: pos.length / 3 };
  }
  const gridObj = buildGridVao();

  function loadGlTexture(url) {
    const tex = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([180, 180, 180, 255]));
    const img = new Image();
    img.onload = () => {
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, img);
      gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    };
    img.src = url;
    return tex;
  }

  function recipeToStr(r) {
    return r ? `${r.kind}:${r.c1},${r.c2},s=${r.scale},b=${r.bump},seed=${r.seed},res=${r.res || 256}` : "";
  }

  function getMatTextures(mat) {
    if (!mat || !mat.texture) return null;
    const key = recipeToStr(mat.texture);
    if (!state.texCache.has(key)) {
      const enc = encodeURIComponent(key);
      state.texCache.set(key, {
        albedo: loadGlTexture(`/api/tex?r=${enc}&map=albedo`),
        normal: loadGlTexture(`/api/tex?r=${enc}&map=normal`),
      });
    }
    return state.texCache.get(key);
  }

  function uploadBinaryMeshes(buf) {
    for (const m of state.meshes) {
      gl.deleteVertexArray(m.vao);
      gl.deleteBuffer(m.vboPos); gl.deleteBuffer(m.vboNorm); gl.deleteBuffer(m.vboUv);
      gl.deleteBuffer(m.ibo); if (m.wireIbo) gl.deleteBuffer(m.wireIbo);
    }
    state.meshes = [];

    const dv = new DataView(buf);
    const bytes = new Uint8Array(buf);
    const td = new TextDecoder();
    let off = 4; // skip version
    const count = dv.getUint32(off, true); off += 4;
    let totalVerts = 0, totalTris = 0;

    for (let i = 0; i < count; i++) {
      const idLen = dv.getUint32(off, true); off += 4;
      const id = td.decode(bytes.subarray(off, off + idLen)); off += idLen;
      const matLen = dv.getUint32(off, true); off += 4;
      const material = td.decode(bytes.subarray(off, off + matLen)); off += matLen;
      while (off % 4 !== 0) off++;

      const worldMat = new Float32Array(buf, off, 16); off += 64;
      const vCount = dv.getUint32(off, true); off += 4;
      const iCount = dv.getUint32(off, true); off += 4;

      const pos = new Float32Array(buf, off, vCount * 3); off += vCount * 12;
      const norm = new Float32Array(buf, off, vCount * 3); off += vCount * 12;
      const uv = new Float32Array(buf, off, vCount * 2); off += vCount * 8;
      const idx = new Uint32Array(buf, off, iCount); off += iCount * 4;

      // Compute world AABB for instant 3D click picking
      const mn = [1e9, 1e9, 1e9], mx = [-1e9, -1e9, -1e9];
      for (let k = 0; k < vCount; k++) {
        const wp = transformPoint(worldMat, pos[k * 3], pos[k * 3 + 1], pos[k * 3 + 2]);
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

      const ibo = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);

      const wire = new Uint32Array(iCount * 2);
      for (let t = 0, w = 0; t < iCount; t += 3) {
        wire[w++] = idx[t]; wire[w++] = idx[t + 1];
        wire[w++] = idx[t + 1]; wire[w++] = idx[t + 2];
        wire[w++] = idx[t + 2]; wire[w++] = idx[t];
      }
      const wireIbo = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, wireIbo); gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, wire, gl.STATIC_DRAW);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
      gl.bindVertexArray(null);

      state.meshes.push({
        id, material, worldMat: new Float32Array(worldMat), aabbMin: mn, aabbMax: mx,
        vao, vboPos, vboNorm, vboUv, ibo, wireIbo, iCount, wireCount: wire.length,
      });
    }
    $("statsText").textContent = `Objects: ${count} | Verts: ${totalVerts} | Tris: ${totalTris}`;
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

  // --- Render Loop ---
  let lastT = performance.now();
  function renderFrame(now) {
    const dt = Math.min(0.05, (now - lastT) / 1000);
    lastT = now;
    if (state.turntable) state.cam.yaw += dt * 0.65;
    if (state.playing) state.animTime += dt;

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.floor(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.floor(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }

    gl.viewport(0, 0, w, h);
    const env = envColors(state.scene?.env || "studio");
    gl.clearColor(env.bg[0], env.bg[1], env.bg[2], 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);

    const cp = Math.cos(state.cam.pitch);
    const eye = [
      state.cam.target[0] + Math.sin(state.cam.yaw) * cp * state.cam.dist,
      state.cam.target[1] + Math.sin(state.cam.pitch) * state.cam.dist,
      state.cam.target[2] + Math.cos(state.cam.yaw) * cp * state.cam.dist,
    ];
    const vp = mulMat4(perspective(state.cam.fov, w / h, 0.05, 250), lookAt(eye, state.cam.target, [0, 1, 0]));
    state.lastVP = vp;
    state.lastEye = eye;

    gl.useProgram(progGrid);
    gl.uniformMatrix4fv(gl.getUniformLocation(progGrid, "uVP"), false, vp);
    gl.bindVertexArray(gridObj.vao);
    gl.drawArrays(gl.LINES, 0, gridObj.count);

    gl.useProgram(progMesh);
    gl.uniformMatrix4fv(gl.getUniformLocation(progMesh, "uVP"), false, vp);
    gl.uniform3fv(gl.getUniformLocation(progMesh, "uCamPos"), eye);
    gl.uniform3fv(gl.getUniformLocation(progMesh, "uSkyTop"), env.top);
    gl.uniform3fv(gl.getUniformLocation(progMesh, "uSkyBot"), env.bot);

    // Upload up to 6 dynamic lights from SceneState
    const lights = state.scene?.lights || [];
    const lCount = Math.min(6, lights.length);
    const lPos = new Float32Array(24);
    const lCol = new Float32Array(24);
    for (let i = 0; i < lCount; i++) {
      const l = lights[i];
      const rgb = hexToRgb(l.color);
      lPos[i * 4] = l.pos[0]; lPos[i * 4 + 1] = l.pos[1]; lPos[i * 4 + 2] = l.pos[2]; lPos[i * 4 + 3] = l.kind === "dir" ? 1 : 0;
      lCol[i * 4] = rgb[0]; lCol[i * 4 + 1] = rgb[1]; lCol[i * 4 + 2] = rgb[2]; lCol[i * 4 + 3] = l.intensity ?? 1.2;
    }
    gl.uniform1i(gl.getUniformLocation(progMesh, "uLightCount"), lCount);
    gl.uniform4fv(gl.getUniformLocation(progMesh, "uLightPos"), lPos);
    gl.uniform4fv(gl.getUniformLocation(progMesh, "uLightCol"), lCol);

    const shadeIdx = { pbr: 0, clay: 1, wire: 2, normal: 3 }[state.shadeMode] ?? 0;
    const mats = state.scene?.materials || {};
    const objMap = new Map((state.scene?.objects || []).map((o) => [o.id, o]));

    for (const m of state.meshes) {
      const mat = mats[m.material] || { color: "#b8c0cc", roughness: 0.55, metallic: 0.1, emissive: "#000000", emissive_intensity: 0, opacity: 1, uv_scale: [1, 1] };
      let modelMat = m.worldMat;
      const obj = objMap.get(m.id);

      // Live modal G/R/S preview override
      if (state.modal && m.id === state.selectedId) {
        modelMat = fromTRS(state.modal.curPos, state.modal.curRot, state.modal.curScale);
      } else if (obj?.anim && state.playing) {
        const a = obj.anim;
        const t = state.animTime * (a.speed || 1);
        const pos = [obj.pos[0], obj.pos[1] + Math.sin(t * 2.5) * (a.bob || 0), obj.pos[2]];
        const rot = [obj.rot[0] + (a.rx || 0) * t, obj.rot[1] + (a.ry || 0) * t, obj.rot[2] + (a.rz || 0) * t];
        modelMat = fromTRS(pos, rot, obj.scale);
      }

      gl.uniformMatrix4fv(gl.getUniformLocation(progMesh, "uModel"), false, modelMat);
      gl.uniform3fv(gl.getUniformLocation(progMesh, "uColor"), hexToRgb(mat.color));
      gl.uniform3fv(gl.getUniformLocation(progMesh, "uEmissive"), hexToRgb(mat.emissive));
      gl.uniform1f(gl.getUniformLocation(progMesh, "uEmissiveInt"), mat.emissive_intensity || 0);
      gl.uniform1f(gl.getUniformLocation(progMesh, "uRough"), mat.roughness ?? 0.55);
      gl.uniform1f(gl.getUniformLocation(progMesh, "uMetal"), mat.metallic ?? 0.1);
      gl.uniform1f(gl.getUniformLocation(progMesh, "uOpacity"), mat.opacity ?? 1.0);
      gl.uniform2fv(gl.getUniformLocation(progMesh, "uUvScale"), mat.uv_scale || [1, 1]);
      gl.uniform1i(gl.getUniformLocation(progMesh, "uShadeMode"), shadeIdx);
      gl.uniform1i(gl.getUniformLocation(progMesh, "uSelected"), m.id === state.selectedId ? 1 : 0);

      const tex = getMatTextures(mat);
      if (tex && shadeIdx === 0) {
        gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, tex.albedo);
        gl.uniform1i(gl.getUniformLocation(progMesh, "uAlbedoMap"), 0);
        gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_2D, tex.normal);
        gl.uniform1i(gl.getUniformLocation(progMesh, "uNormalMap"), 1);
        gl.uniform1i(gl.getUniformLocation(progMesh, "uHasTex"), 1);
      } else {
        gl.uniform1i(gl.getUniformLocation(progMesh, "uHasTex"), 0);
      }

      gl.bindVertexArray(m.vao);
      if (shadeIdx === 2) {
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.wireIbo);
        gl.drawElements(gl.LINES, m.wireCount, gl.UNSIGNED_INT, 0);
      } else {
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.ibo);
        gl.drawElements(gl.TRIANGLES, m.iCount, gl.UNSIGNED_INT, 0);
      }
    }
    gl.bindVertexArray(null);
    requestAnimationFrame(renderFrame);
  }
  requestAnimationFrame(renderFrame);

  // --- 3D Ray Picking ---
  function pickAt(clientX, clientY) {
    if (!state.lastVP) return;
    const invVP = invertMat4(state.lastVP);
    if (!invVP) return;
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
    const pNear = unproj(-1);
    const pFar = unproj(1);
    let dx = pFar[0] - pNear[0], dy = pFar[1] - pNear[1], dz = pFar[2] - pNear[2];
    const l = Math.hypot(dx, dy, dz) || 1;
    const dir = [dx / l, dy / l, dz / l];

    let bestId = null, bestT = 1e9;
    for (const m of state.meshes) {
      const t = rayAABB(pNear, dir, m.aabbMin, m.aabbMax);
      if (t !== null && t < bestT) { bestT = t; bestId = m.id; }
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
    const m = state.modal;
    const id = state.selectedId;
    state.modal = null;
    updateModalBanner();
    const cmd = m.mode === "G"
      ? `move ${id} ${m.curPos.map((v) => v.toFixed(3)).join(",")}`
      : m.mode === "R"
      ? `rot ${id} ${m.curRot.map((v) => v.toFixed(1)).join(",")}`
      : `scale ${id} ${m.curScale.map((v) => v.toFixed(3)).join(",")}`;
    execDsl(cmd, false);
  }

  function cancelModal() {
    state.modal = null;
    updateModalBanner();
  }

  // --- Mouse & Camera Controls ---
  let dragMode = null, prevX = 0, prevY = 0, downX = 0, downY = 0, lastMouseX = 0, lastMouseY = 0;
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener("mousedown", (e) => {
    if (state.modal) {
      if (e.button === 0) commitModal(); else cancelModal();
      return;
    }
    downX = prevX = e.clientX; downY = prevY = e.clientY;
    dragMode = (e.button === 2 || e.button === 1 || e.shiftKey) ? "pan" : "orbit";
  });
  window.addEventListener("mouseup", (e) => {
    if (dragMode && Math.hypot(e.clientX - downX, e.clientY - downY) < 4 && e.button === 0) {
      pickAt(e.clientX, e.clientY);
    }
    dragMode = null;
  });
  window.addEventListener("mousemove", (e) => {
    lastMouseX = e.clientX; lastMouseY = e.clientY;
    if (state.modal) {
      const m = state.modal;
      const dx = (e.clientX - m.startX) * 0.012;
      const dy = -(e.clientY - m.startY) * 0.012;
      if (m.mode === "G") {
        m.curPos = [...m.origPos];
        if (m.axis === "x") m.curPos[0] += dx;
        else if (m.axis === "y") m.curPos[1] += dy;
        else if (m.axis === "z") m.curPos[2] += dx;
        else { m.curPos[0] += dx * Math.cos(state.cam.yaw); m.curPos[2] -= dx * Math.sin(state.cam.yaw); m.curPos[1] += dy; }
      } else if (m.mode === "R") {
        const deg = (e.clientX - m.startX) * 0.6;
        m.curRot = [...m.origRot];
        if (m.axis === "x") m.curRot[0] += deg;
        else if (m.axis === "z") m.curRot[2] += deg;
        else m.curRot[1] += deg;
      } else if (m.mode === "S") {
        const f = Math.max(0.05, 1 + dx * 0.8);
        m.curScale = [...m.origScale];
        if (m.axis === "x") m.curScale[0] *= f;
        else if (m.axis === "y") m.curScale[1] *= f;
        else if (m.axis === "z") m.curScale[2] *= f;
        else { m.curScale[0] *= f; m.curScale[1] *= f; m.curScale[2] *= f; }
      }
      updateModalBanner();
      return;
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
      state.cam.target[0] -= dx * rx * sp;
      state.cam.target[2] -= dx * rz * sp;
      state.cam.target[1] += dy * sp;
    }
  });
  canvas.addEventListener("wheel", (e) => {
    e.preventDefault();
    state.cam.dist = Math.max(0.8, Math.min(50, state.cam.dist * (1 + Math.sign(e.deltaY) * 0.1)));
  }, { passive: false });

  // --- API & UI Sync ---
  async function execDsl(dsl, logIt = true) {
    const res = await fetch("/api/exec", { method: "POST", body: dsl });
    const rep = await res.json();
    if (logIt) {
      $("dslLog").textContent = rep.errors?.length
        ? `Errors:\n${rep.errors.join("\n")}\n\n${rep.summary}`
        : `OK (${rep.executed} ops)\n${rep.summary}`;
    }
    await refreshScene();
    return rep;
  }

  async function refreshScene() {
    const [stRes, binRes] = await Promise.all([fetch("/api/state"), fetch("/api/meshes.bin")]);
    const data = await stRes.json();
    const bin = await binRes.arrayBuffer();
    state.scene = data.state;
    state.dsl = data.dsl;
    state.summary = data.summary;
    state.spec = data.spec;
    uploadBinaryMeshes(bin);
    renderUI();
  }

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

    const out = $("outlinerList");
    out.innerHTML = "";
    for (const obj of s.objects) {
      const div = document.createElement("div");
      div.className = "list-item" + (obj.id === state.selectedId ? " selected" : "");
      div.innerHTML = `<span class="kind">${obj.kind}</span><span class="name">${obj.id}</span>`;
      const btnVis = document.createElement("button");
      btnVis.className = "icon-btn";
      btnVis.textContent = obj.visible ? "O" : "-";
      btnVis.onclick = (e) => { e.stopPropagation(); execDsl(`${obj.visible ? "hide" : "show"} ${obj.id}`, false); };
      div.appendChild(btnVis);
      div.onclick = () => { state.selectedId = obj.id; renderUI(); };
      out.appendChild(div);
    }

    const mlist = $("materialList");
    const matKeys = Object.keys(s.materials || {});
    mlist.innerHTML = "";
    for (const mk of matKeys) {
      const mat = s.materials[mk];
      const div = document.createElement("div");
      div.className = "list-item";
      div.innerHTML = `<span class="swatch" style="background:${mat.color}"></span><span class="name">${mk}</span><span class="kind">${mat.texture ? mat.texture.kind : "pbr"}</span>`;
      div.onclick = () => { $("texMatSelect").value = mk; loadMatEditor(mk); switchTab("mat"); };
      mlist.appendChild(div);
    }

    const fillSel = (sel, keys) => {
      const prev = sel.value;
      sel.innerHTML = keys.map((k) => `<option value="${k}">${k}</option>`).join("");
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
      $("posX").value = selObj.pos[0]; $("posY").value = selObj.pos[1]; $("posZ").value = selObj.pos[2];
      $("rotX").value = selObj.rot[0]; $("rotY").value = selObj.rot[1]; $("rotZ").value = selObj.rot[2];
      $("sclX").value = selObj.scale[0]; $("sclY").value = selObj.scale[1]; $("sclZ").value = selObj.scale[2];
      $("activeModList").innerHTML = selObj.mods.length
        ? selObj.mods.map((md) => `<div class="mod-chip"><span>${md}</span></div>`).join("")
        : `<div class="muted">No modifiers</div>`;
    } else {
      $("objInspectorEmpty").classList.remove("hidden"); $("objInspector").classList.add("hidden");
      $("modEmpty").classList.remove("hidden"); $("modPanel").classList.add("hidden");
    }
    if ($("texMatSelect").value) loadMatEditor($("texMatSelect").value);
  }

  function loadMatEditor(matId) {
    const mat = state.scene?.materials?.[matId];
    if (!mat) return;
    $("matColor").value = mat.color?.startsWith("#") ? mat.color.slice(0, 7) : "#b8c0cc";
    $("matEmissive").value = mat.emissive?.startsWith("#") ? mat.emissive.slice(0, 7) : "#000000";
    $("matRough").value = mat.roughness; $("valRough").textContent = Number(mat.roughness).toFixed(2);
    $("matMetal").value = mat.metallic; $("valMetal").textContent = Number(mat.metallic).toFixed(2);
    $("matEmInt").value = mat.emissive_intensity; $("valEmInt").textContent = Number(mat.emissive_intensity).toFixed(2);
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
    if (kind === "text") cmd = `text ${id} "MESHFORGE" 0.25 1.0 @0,0.5,0`;
    state.selectedId = id;
    execDsl(cmd);
    e.target.value = "";
  });

  $("presetSelect").addEventListener("change", (e) => {
    if (!e.target.value) return;
    state.selectedId = null;
    execDsl(`preset ${e.target.value}`).then(() => { $("dslInput").value = state.dsl; syncCameraFromScene(); });
    e.target.value = "";
  });

  $("envSelect").addEventListener("change", (e) => execDsl(`env ${e.target.value}`, false));
  $("btnUndo").onclick = () => execDsl("undo", false);
  $("btnRedo").onclick = () => execDsl("redo", false);
  $("btnGroundAll").onclick = () => execDsl("ground all", false);
  $("btnClear").onclick = () => { state.selectedId = null; execDsl("clear"); };

  $("btnExpGlb").onclick = () => window.open("/api/export/glb");
  $("btnExpObj").onclick = () => window.open("/api/export/obj");
  $("btnExpStl").onclick = () => window.open("/api/export/stl");
  $("btnExpPng").onclick = () => window.open("/api/render.png?res=768");
  $("btnExpSheet").onclick = () => window.open("/api/render-sheet.png?res=768");
  $("btnExpDsl").onclick = () => window.open("/api/export/mforge");

  $("btnRunDsl").onclick = () => { const code = $("dslInput").value.trim(); if (code) execDsl(code); };
  $("dslInput").addEventListener("keydown", (e) => { if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); $("btnRunDsl").click(); } });
  $("btnLoadDsl").onclick = () => { $("dslInput").value = state.dsl; };
  $("btnCopySpec").onclick = () => { navigator.clipboard?.writeText(state.spec); $("dslLog").textContent = "Copied MeshForge Micro-DSL Spec (~290 tokens)!"; };
  $("btnCopySummary").onclick = () => { navigator.clipboard?.writeText(state.summary); $("dslLog").textContent = "Copied compact scene summary!"; };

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

  document.querySelectorAll("[data-mod]").forEach((b) => {
    b.addEventListener("click", () => { if (state.selectedId) execDsl(`mod ${state.selectedId} ${b.dataset.mod}`, false); });
  });
  $("btnAddCustomMod").onclick = () => { const v = $("inpCustomMod").value.trim(); if (state.selectedId && v) execDsl(`mod ${state.selectedId} ${v}`, false); };

  document.querySelectorAll("[data-csg]").forEach((b) => {
    b.addEventListener("click", () => {
      const tgt = $("csgTargetSelect").value;
      if (state.selectedId && tgt) execDsl(`bool ${b.dataset.csg} ${state.selectedId} ${tgt}`);
    });
  });

  $("btnNewMat").onclick = () => {
    const id = `mat_${state.matCounter++}`;
    execDsl(`mat ${id} #77aaff r=0.4 m=0.3`, false).then(() => { $("texMatSelect").value = id; loadMatEditor(id); switchTab("mat"); });
  };
  $("texMatSelect").addEventListener("change", (e) => loadMatEditor(e.target.value));
  ["matRough", "matMetal", "matEmInt", "texScale", "texBump"].forEach((id) => {
    $(id).addEventListener("input", () => {
      $("valRough").textContent = Number($("matRough").value).toFixed(2);
      $("valMetal").textContent = Number($("matMetal").value).toFixed(2);
      $("valEmInt").textContent = Number($("matEmInt").value).toFixed(2);
      $("valTexScale").textContent = $("texScale").value;
      $("valTexBump").textContent = Number($("texBump").value).toFixed(2);
    });
  });
  ["texKind", "texC1", "texC2", "texScale", "texBump", "texSeed"].forEach((id) => $(id).addEventListener("change", updateTexPreviews));
  $("btnApplyMat").onclick = () => {
    const id = $("texMatSelect").value;
    if (!id) return;
    execDsl(`mat ${id} ${$("matColor").value} r=${$("matRough").value} m=${$("matMetal").value} e=${$("matEmissive").value} ei=${$("matEmInt").value} tex=${buildTexRecipeFromUI()}`, false);
  };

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
  $("btnPlay").classList.add("active");
  $("btnPlay").onclick = (e) => { state.playing = !state.playing; e.target.classList.toggle("active", state.playing); };
  $("btnSpin").onclick = (e) => { state.turntable = !state.turntable; e.target.classList.toggle("active", state.turntable); };

  // Blender Keyboard Shortcuts: G/R/S + X/Y/Z + Enter/Esc + Z + F + Delete + Ctrl+Z/Y
  window.addEventListener("keydown", (e) => {
    if (e.target.tagName === "INPUT" || e.target.tagName === "TEXTAREA" || e.target.tagName === "SELECT") return;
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
    ev.onmessage = () => refreshScene();
    ev.onerror = () => { $("liveBadge").textContent = "OFFLINE"; $("liveBadge").classList.add("off"); };
  }

  fetch("/api/presets").then((r) => r.json()).then((list) => {
    const sel = $("presetSelect");
    for (const p of list) {
      const opt = document.createElement("option");
      opt.value = p.name;
      opt.textContent = `${p.name} — ${p.desc.slice(0, 32)}`;
      sel.appendChild(opt);
    }
  });
  refreshScene().then(() => { $("dslInput").value = state.dsl; syncCameraFromScene(); });
  connectSSE();
})();

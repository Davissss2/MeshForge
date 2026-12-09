// MeshForge Studio — Zero-Dependency Native WebGL2 PBR + AAA Layered VFX + GPU Skinning & Rigging Viewport
(() => {
  const $ = (id) => document.getElementById(id);

  const state = {
    scene: null,
    dsl: "",
    summary: "",
    spec: "",
    meshes: [],
    selectedId: null,
    selectedVfx: null,
    selectedVfxLayer: null,
    selectedRig: null,
    selectedBone: null,
    showBones: true,
    showGizmos: true,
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
    vfxCounter: 1,
    rigCounter: 1,
    modal: null,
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

  function identMat4() {
    return new Float32Array([1,0,0,0, 0,1,0,0, 0,0,1,0, 0,0,0,1]);
  }

  function fromTrans(t) {
    return new Float32Array([1,0,0,0, 0,1,0,0, 0,0,1,0, t[0],t[1],t[2],1]);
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

  // --- Keyframe Clip Sampling & Skeleton Evaluation (Matches Rust 1:1) ---
  function evalEase(ease, u) {
    const x = Math.max(0, Math.min(1, u));
    if (ease === "step") return x < 1 ? 0 : 1;
    if (ease === "ease_in" || ease === "in") return x * x * x;
    if (ease === "ease_out" || ease === "out") return 1 - Math.pow(1 - x, 3);
    if (ease === "smooth" || ease === "ease" || ease === "cubic") return x * x * (3 - 2 * x);
    return x;
  }

  function sampleClipTarget(clip, target, prop, t) {
    if (!clip || !clip.tracks) return null;
    const tr = clip.tracks.find((x) => x.target === target && x.prop === prop);
    if (!tr || !tr.keys || !tr.keys.length) return null;
    const keys = tr.keys;
    if (keys.length === 1 || t <= keys[0].time) return keys[0].value;
    const last = keys[keys.length - 1];
    if (t >= last.time) return last.value;
    for (let i = 0; i < keys.length - 1; i++) {
      const k0 = keys[i], k1 = keys[i + 1];
      if (t >= k0.time && t <= k1.time) {
        const u = (t - k0.time) / Math.max(1e-6, k1.time - k0.time);
        const e = evalEase(k0.ease, u);
        return [
          k0.value[0] + (k1.value[0] - k0.value[0]) * e,
          k0.value[1] + (k1.value[1] - k0.value[1]) * e,
          k0.value[2] + (k1.value[2] - k0.value[2]) * e,
        ];
      }
    }
    return last.value;
  }

  function computeRigPose(rig, clip, t) {
    const bones = rig.bones || [];
    const n = bones.length;
    const idxMap = new Map(bones.map((b, i) => [b.name, i]));
    const worldPose = new Array(n);
    const skinFlat = new Float32Array(32 * 16);
    for (let k = 0; k < 32; k++) { skinFlat.set(identMat4(), k * 16); }
    const computed = new Array(n).fill(false);

    for (let pass = 0; pass < n; pass++) {
      let prog = false;
      for (let i = 0; i < n; i++) {
        if (computed[i]) continue;
        const b = bones[i];
        const pi = b.parent != null && idxMap.has(b.parent) ? idxMap.get(b.parent) : -1;
        if (pi >= 0 && !computed[pi]) continue;
        const tk = `${rig.id}:${b.name}`;
        const aRot = sampleClipTarget(clip, tk, "rot", t) || [0, 0, 0];
        const aPos = sampleClipTarget(clip, tk, "pos", t) || [0, 0, 0];
        const rot = [b.rot[0] + aRot[0], b.rot[1] + aRot[1], b.rot[2] + aRot[2]];
        const poff = [b.pos_offset[0] + aPos[0], b.pos_offset[1] + aPos[1], b.pos_offset[2] + aPos[2]];
        const base = pi >= 0
          ? [b.head[0] - bones[pi].head[0], b.head[1] - bones[pi].head[1], b.head[2] - bones[pi].head[2]]
          : b.head;
        const local = fromTRS([base[0] + poff[0], base[1] + poff[1], base[2] + poff[2]], rot, [1, 1, 1]);
        worldPose[i] = pi >= 0 ? mulMat4(worldPose[pi], local) : local;
        const invBind = fromTrans([-b.head[0], -b.head[1], -b.head[2]]);
        if (i < 32) skinFlat.set(mulMat4(worldPose[i], invBind), i * 16);
        computed[i] = true;
        prog = true;
      }
      if (!prog) break;
    }
    return { worldPose, skinFlat, idxMap };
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

  // Vertex Shader with GPU Linear Blend Skinning (up to 32 bones!)
  const meshVS = `#version 300 es
  precision highp float;
  layout(location=0) in vec3 aPos;
  layout(location=1) in vec3 aNorm;
  layout(location=2) in vec2 aUv;
  layout(location=3) in vec4 aJoints;
  layout(location=4) in vec4 aWeights;
  uniform mat4 uVP;
  uniform mat4 uModel;
  uniform int uSkinned;
  uniform mat4 uBoneMats[32];
  out vec3 vWorldPos;
  out vec3 vNorm;
  out vec2 vUv;
  void main() {
    vec4 wp = uModel * vec4(aPos, 1.0);
    vec3 wn = normalize(mat3(uModel) * aNorm);
    if (uSkinned == 1) {
      int j0 = int(aJoints.x + 0.5);
      int j1 = int(aJoints.y + 0.5);
      int j2 = int(aJoints.z + 0.5);
      int j3 = int(aJoints.w + 0.5);
      mat4 skinM = uBoneMats[j0] * aWeights.x + uBoneMats[j1] * aWeights.y
                 + uBoneMats[j2] * aWeights.z + uBoneMats[j3] * aWeights.w;
      wp = skinM * wp;
      wn = normalize(mat3(skinM) * wn);
    }
    vWorldPos = wp.xyz;
    vNorm = wn;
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
  uniform vec4 uLightPos[6];
  uniform vec4 uLightCol[6];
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

    col *= 1.1;
    col = clamp((col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
    col = pow(col, vec3(1.0 / 2.2));
    fragColor = vec4(col, uOpacity);
  }`;

  // AAA Real-Time GPU Multi-Layer VFX Shader (up to 8 stacked procedural textures + flowmap distortion + intervals!)
  const vfxFS = `#version 300 es
  precision highp float;
  in vec3 vWorldPos;
  in vec3 vNorm;
  in vec2 vUv;
  uniform float uTime;
  uniform float uStackDur;
  uniform int uLayerCount;
  uniform int uPat[8];       // 0:fbm 1:voronoi 2:ridged 3:ring 4:radial 5:slash 6:swirl 7:flames 8:sparks 9:hex 10:scanline 11:gradient
  uniform int uBlend[8];     // 0:add 1:alpha 2:mul 3:screen 4:erode 5:distort
  uniform vec3 uC1[8];
  uniform vec3 uC2[8];
  uniform vec4 uScalePan[8]; // sx, sy, px, py
  uniform vec4 uRpwSeed[8];  // rot, polar, warp, seed
  uniform vec4 uTimeEnv[8];  // start, dur, interval, fadeInOut(packed)
  uniform vec4 uEio[8];      // erode, edgeGlow, intensity, opacity
  uniform int uSelected;
  out vec4 fragColor;

  float hash21(vec2 p, float seed) {
    p = fract(p * vec2(123.34 + seed * 1.17, 456.21 - seed * 0.73));
    p += dot(p, p + 45.32 + seed);
    return fract(p.x * p.y);
  }
  float vnoise(vec2 p, float seed) {
    vec2 i = floor(p), f = fract(p);
    vec2 u = f * f * (3.0 - 2.0 * f);
    float a = hash21(i, seed);
    float b = hash21(i + vec2(1.0, 0.0), seed);
    float c = hash21(i + vec2(0.0, 1.0), seed);
    float d = hash21(i + vec2(1.0, 1.0), seed);
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
  }
  float fbm(vec2 p, float seed) {
    float s = 0.0, a = 0.5;
    for (int i = 0; i < 4; i++) {
      s += vnoise(p, seed + float(i) * 19.0) * a;
      p = p * 2.03 + vec2(11.7, -7.3);
      a *= 0.5;
    }
    return s / 0.9375;
  }
  float ridged(vec2 p, float seed) {
    float s = 0.0, a = 0.55, norm = 0.0;
    for (int i = 0; i < 4; i++) {
      float n = 1.0 - abs(vnoise(p, seed + float(i) * 29.0) * 2.0 - 1.0);
      s += n * n * a;
      norm += a;
      p = p * 2.1 + vec2(5.3, 9.1);
      a *= 0.5;
    }
    return s / norm;
  }
  vec2 voronoi(vec2 x, float seed) {
    vec2 n = floor(x);
    float d1 = 8.0, d2 = 8.0;
    for (int j = -1; j <= 1; j++) {
      for (int i = -1; i <= 1; i++) {
        vec2 g = n + vec2(float(i), float(j));
        vec2 o = vec2(hash21(g, seed), hash21(g, seed + 17.0));
        float d = length(g + o - x);
        if (d < d1) { d2 = d1; d1 = d; }
        else if (d < d2) { d2 = d; }
      }
    }
    return vec2(d1, d2 - d1);
  }

  float evalPattern(int pat, vec2 rawUv, vec2 sp, vec2 pan, float rot, float polar, float warp, float seed, float t, float localU, float hasDur, vec2 extWarp) {
    vec2 uv = rawUv + extWarp;
    if (abs(rot) > 0.001) {
      float ang = radians(rot * t);
      float ca = cos(ang), sa = sin(ang);
      vec2 d = uv - 0.5;
      uv = vec2(0.5 + d.x * ca - d.y * sa, 0.5 + d.x * sa + d.y * ca);
    }
    vec2 puv = uv;
    if (polar > 0.5) {
      vec2 d = uv - 0.5;
      puv = vec2(fract(atan(d.y, d.x) / 6.2831853), length(d) * 2.0);
    }
    vec2 s = puv * sp + pan * t;
    if (abs(warp) > 0.001) {
      vec2 wv = vec2(fbm(s + vec2(2.3, -1.7), seed + 101.0) - 0.5, fbm(s + vec2(-4.1, 3.1), seed + 211.0) - 0.5);
      s += wv * warp * 2.2;
    }
    if (pat == 1) { // voronoi
      vec2 v = voronoi(s, seed);
      return clamp((1.0 - smoothstep(0.02, 0.24, v.y)) * 0.85 + pow(clamp(1.0 - v.x, 0.0, 1.0), 2.0) * 0.45, 0.0, 1.0);
    } else if (pat == 2) { // ridged / lightning
      return pow(smoothstep(0.42, 0.92, ridged(s, seed)), 1.5);
    } else if (pat == 3) { // shockwave ring
      float r = length(uv - 0.5) * 2.0;
      float rad = 0.14 + (hasDur > 0.5 ? localU : fract(t * 0.65)) * 0.78;
      float wn = (fbm(s * 2.5, seed) - 0.5) * 0.08 * (0.2 + warp);
      return clamp((1.0 - smoothstep(0.015, 0.14, abs(r + wn - rad))) * (1.0 - smoothstep(0.85, 1.0, r)), 0.0, 1.0);
    } else if (pat == 4) { // radial
      return pow(1.0 - smoothstep(0.0, 0.98, length(uv - 0.5) * 2.0), 1.8);
    } else if (pat == 5) { // slash
      float vm = smoothstep(0.0, 0.75, 1.0 - abs(uv.y - 0.52) * 2.15);
      float hp = (hasDur > 0.5 ? localU : fract(t * 0.9)) * 1.15;
      float tail = smoothstep(hp - 0.72, hp - 0.06, rawUv.x) * (1.0 - smoothstep(hp - 0.04, hp + 0.08, rawUv.x));
      float streak = ridged(s * vec2(2.2, 1.4), seed);
      float core = pow(clamp(1.0 - abs(uv.y - 0.62) * 6.0, 0.0, 1.0), 2.0);
      return clamp((vm * (0.35 + 0.85 * streak) + core * 0.6) * (0.25 + 0.95 * tail), 0.0, 1.0);
    } else if (pat == 6) { // swirl
      vec2 d = uv - 0.5;
      float r = length(d) * 2.0;
      float ang = atan(d.y, d.x) + r * 4.2 - t * 2.6;
      float arms = sin(ang * max(sp.x, 2.0)) * 0.5 + 0.5;
      float n = fbm(vec2(ang * 0.8, r * 3.0 - t * 1.4), seed);
      float m = smoothstep(0.06, 0.28, r) * (1.0 - smoothstep(0.68, 0.98, r));
      return clamp((arms * 0.65 + n * 0.55) * m, 0.0, 1.0);
    } else if (pat == 7) { // flames
      float n = fbm(s, seed);
      float n2 = ridged(s * vec2(1.7, 1.5) + vec2(3.1, -t * 1.2), seed + 7.0);
      float vert = pow(1.0 - smoothstep(0.15, 0.96, rawUv.y), 0.85);
      float side = 1.0 - smoothstep(0.25, 0.52, abs(rawUv.x - 0.5));
      return clamp((n * 0.72 + n2 * 0.45) * vert * (0.35 + 0.65 * side) * 1.35, 0.0, 1.0);
    } else if (pat == 8) { // sparks
      vec2 v = voronoi(s, seed);
      float spk = pow(1.0 - smoothstep(0.0, 0.16, v.x), 3.0);
      float flk = 0.55 + 0.45 * vnoise(s * 0.7 + vec2(0.0, t * 5.0), seed + 53.0);
      return clamp(spk * flk * 1.4, 0.0, 1.0);
    } else if (pat == 9) { // hex
      vec2 h = vec2(s.x, s.y * 1.1547);
      vec2 g = h - floor(h + 0.5);
      float d = max(abs(g.x), abs(g.x) * 0.5 + abs(g.y) * 0.866);
      float pulse = 0.65 + 0.35 * sin(rawUv.y * 6.283 - t * 4.0);
      return clamp(smoothstep(0.41, 0.49, d) * pulse, 0.0, 1.0);
    } else if (pat == 10) { // scanline
      return clamp(0.25 + 0.75 * pow(sin(s.y * 6.28318) * 0.5 + 0.5, 2.0), 0.0, 1.0);
    } else if (pat == 11) { // gradient
      return clamp(1.0 - rawUv.y, 0.0, 1.0);
    }
    return smoothstep(0.22, 0.82, fbm(s, seed));
  }

  void main() {
    vec3 accRgb = vec3(0.0);
    float accA = 0.0;
    vec2 extWarp = vec2(0.0);
    float t = uTime;

    for (int i = 0; i < 8; i++) {
      if (i >= uLayerCount) break;
      float startT = uTimeEnv[i].x;
      float dur = uTimeEnv[i].y;
      float interval = uTimeEnv[i].z;
      float op = uEio[i].w;
      if (op <= 0.001 || t < startT) continue;

      float elapsed = t - startT;
      float localU = 0.0;
      float envA = 1.0;
      float hasDur = (dur > 0.001 || interval > 0.001) ? 1.0 : 0.0;
      if (interval > 0.001) {
        float lt = mod(elapsed, interval);
        float ad = dur > 0.001 ? dur : interval;
        if (lt > ad) continue;
        localU = clamp(lt / ad, 0.0, 1.0);
        envA = smoothstep(0.0, 0.12, localU) * (1.0 - smoothstep(0.75, 1.0, localU));
      } else if (dur > 0.001) {
        float cyc = max(uStackDur, dur);
        float lt = mod(elapsed, cyc);
        if (lt > dur) continue;
        localU = clamp(lt / dur, 0.0, 1.0);
        envA = smoothstep(0.0, 0.12, localU) * (1.0 - smoothstep(0.75, 1.0, localU));
      } else {
        localU = mod(elapsed, max(uStackDur, 1.0)) / max(uStackDur, 1.0);
      }

      float val = evalPattern(uPat[i], vUv, uScalePan[i].xy, uScalePan[i].zw, uRpwSeed[i].x, uRpwSeed[i].y, uRpwSeed[i].z, uRpwSeed[i].w, t, localU, hasDur, extWarp);
      if (uBlend[i] == 5) { // distort flowmap
        float val2 = evalPattern(uPat[i], vUv + vec2(0.17, 0.29), uScalePan[i].xy, uScalePan[i].zw, uRpwSeed[i].x, uRpwSeed[i].y, uRpwSeed[i].z, uRpwSeed[i].w, t, localU, hasDur, vec2(0.0));
        extWarp += (vec2(val, val2) - 0.5) * op * envA * 0.22;
        continue;
      }

      float erode = uEio[i].x;
      float edgeGlow = uEio[i].y;
      float la = val;
      float eb = 0.0;
      if (erode > 0.001) {
        float th = localU * erode * 0.92;
        la = smoothstep(th, th + 0.14, val);
        eb = smoothstep(th - 0.03, th + 0.06, val) * (1.0 - smoothstep(th + 0.06, th + 0.18, val)) * edgeGlow;
      }
      la = clamp(la * op * envA, 0.0, 1.0);

      vec3 c1 = pow(max(uC1[i], vec3(0.0)), vec3(2.2));
      vec3 c2 = pow(max(uC2[i], vec3(0.0)), vec3(2.2));
      vec3 lrgb = mix(c1, c2, clamp(val * 1.15, 0.0, 1.0)) * uEio[i].z * (1.0 + eb * 2.2);

      int bl = uBlend[i];
      if (bl == 2) { // mul/mask
        float m = mix(1.0, val * envA, op);
        accRgb *= m; accA *= m;
      } else if (bl == 4) { // sub/erode
        float sk = clamp(val * op * envA, 0.0, 1.0);
        accA = max(0.0, accA - sk);
        accRgb *= (1.0 - sk * 0.85);
      } else if (bl == 1) { // alpha
        accRgb = mix(accRgb, lrgb, la);
        accA = clamp(accA + la * (1.0 - accA), 0.0, 1.0);
      } else if (bl == 3) { // screen
        vec3 s = clamp(lrgb * la, 0.0, 1.0);
        accRgb += s * (1.0 - clamp(accRgb, 0.0, 1.0));
        accA = clamp(accA + la * (1.0 - accA), 0.0, 1.0);
      } else { // add
        accRgb += lrgb * la;
        accA = clamp(accA + la * 0.85, 0.0, 1.0);
      }
    }

    if (accA < 0.01 && uSelected == 0) discard;
    vec3 col = accRgb;
    if (uSelected == 1) col += vec3(0.5, 0.25, 0.05) * 0.25;
    col = clamp((col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
    col = pow(col, vec3(1.0 / 2.2));
    fragColor = vec4(col, max(accA, uSelected == 1 ? 0.18 : 0.0));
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
  void main() { fragColor = vec4(vCol, 0.92); }`;

  // 3D Physics Particle Point-Sprite Shader (soft radial HDR glow!)
  const partVS = `#version 300 es
  precision highp float;
  layout(location=0) in vec3 aPos;
  layout(location=1) in vec4 aCol;
  layout(location=2) in float aSize;
  uniform mat4 uVP;
  uniform float uProjScale;
  out vec4 vCol;
  void main() {
    vec4 cp = uVP * vec4(aPos, 1.0);
    gl_Position = cp;
    gl_PointSize = clamp((aSize * uProjScale) / max(cp.w, 0.15), 2.0, 96.0);
    vCol = aCol;
  }`;
  const partFS = `#version 300 es
  precision highp float;
  in vec4 vCol;
  out vec4 fragColor;
  void main() {
    vec2 d = gl_PointCoord * 2.0 - 1.0;
    // Razor-sharp 4-point diamond star glint (ZERO circular blobs!)
    float ax = abs(d.x), ay = abs(d.y);
    float star = max(
      clamp(1.0 - ax * 4.2, 0.0, 1.0) * clamp(1.0 - ay * 1.1, 0.0, 1.0),
      clamp(1.0 - ay * 4.2, 0.0, 1.0) * clamp(1.0 - ax * 1.1, 0.0, 1.0)
    );
    float diamond = clamp(1.0 - (ax + ay) * 1.65, 0.0, 1.0);
    float fall = max(star * star, diamond * diamond);
    if (fall <= 0.015) discard;
    vec3 c = vCol.rgb * (0.8 + 0.9 * diamond);
    c = clamp((c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14), 0.0, 1.0);
    c = pow(c, vec3(1.0 / 2.2));
    fragColor = vec4(c, vCol.a * fall);
  }`;

  const progMesh = makeProgram(meshVS, meshFS);
  const progVfx = makeProgram(meshVS, vfxFS);
  const progGrid = makeProgram(gridVS, gridFS);
  const progPart = makeProgram(partVS, partFS);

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
      const enc = encodeURIComponent(key);
      state.texCache.set(key, {
        albedo: loadGlTexture(`/api/tex?r=${enc}&map=albedo`, isNearest),
        normal: loadGlTexture(`/api/tex?r=${enc}&map=normal`, isNearest),
      });
    }
    return state.texCache.get(key);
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
        id, material, rigName, worldMat: new Float32Array(worldMat), aabbMin: mn, aabbMax: mx,
        vao, vboPos, vboNorm, vboUv, vboJoints, vboWeights, ibo, wireIbo, iCount, wireCount: wire.length,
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

  const PAT_MAP = { fbm:0, noise:0, voronoi:1, cells:1, ridged:2, lightning:2, ring:3, shockwave:3, radial:4, glow:4, slash:5, arc:5, swirl:6, vortex:6, flames:7, fire:7, sparks:8, stars:8, hex:9, rune:9, scanline:10, gradient:11 };
  const BLEND_MAP = { add:0, alpha:1, over:1, mul:2, mask:2, screen:3, erode:4, sub:4, distort:5 };

  function uploadVfxUniforms(stack, t, selected) {
    const layers = (stack.layers || []).filter((l) => l.enabled !== false).slice(0, 8);
    const n = layers.length;
    const pat = new Int32Array(8), bl = new Int32Array(8);
    const c1 = new Float32Array(24), c2 = new Float32Array(24);
    const sp = new Float32Array(32), rpw = new Float32Array(32), tenv = new Float32Array(32), eio = new Float32Array(32);
    for (let i = 0; i < n; i++) {
      const l = layers[i];
      pat[i] = PAT_MAP[l.pattern] ?? 0;
      bl[i] = BLEND_MAP[l.blend] ?? 0;
      const rgb1 = hexToRgb(l.c1), rgb2 = hexToRgb(l.c2);
      c1[i*3] = rgb1[0]; c1[i*3+1] = rgb1[1]; c1[i*3+2] = rgb1[2];
      c2[i*3] = rgb2[0]; c2[i*3+1] = rgb2[1]; c2[i*3+2] = rgb2[2];
      sp[i*4] = l.scale?.[0] ?? 3; sp[i*4+1] = l.scale?.[1] ?? 3; sp[i*4+2] = l.pan?.[0] ?? 0; sp[i*4+3] = l.pan?.[1] ?? 0;
      rpw[i*4] = l.rot ?? 0; rpw[i*4+1] = l.polar ? 1 : 0; rpw[i*4+2] = l.warp ?? 0; rpw[i*4+3] = l.seed ?? 1;
      tenv[i*4] = l.start ?? 0; tenv[i*4+1] = l.dur ?? 0; tenv[i*4+2] = l.interval ?? 0; tenv[i*4+3] = 0;
      eio[i*4] = l.erode ?? 0; eio[i*4+1] = l.edge_glow ?? 0; eio[i*4+2] = l.intensity ?? 2.0; eio[i*4+3] = l.opacity ?? 1.0;
    }
    gl.uniform1f(gl.getUniformLocation(progVfx, "uTime"), t);
    gl.uniform1f(gl.getUniformLocation(progVfx, "uStackDur"), stack.duration || 2.4);
    gl.uniform1i(gl.getUniformLocation(progVfx, "uLayerCount"), n);
    gl.uniform1iv(gl.getUniformLocation(progVfx, "uPat"), pat);
    gl.uniform1iv(gl.getUniformLocation(progVfx, "uBlend"), bl);
    gl.uniform3fv(gl.getUniformLocation(progVfx, "uC1"), c1);
    gl.uniform3fv(gl.getUniformLocation(progVfx, "uC2"), c2);
    gl.uniform4fv(gl.getUniformLocation(progVfx, "uScalePan"), sp);
    gl.uniform4fv(gl.getUniformLocation(progVfx, "uRpwSeed"), rpw);
    gl.uniform4fv(gl.getUniformLocation(progVfx, "uTimeEnv"), tenv);
    gl.uniform4fv(gl.getUniformLocation(progVfx, "uEio"), eio);
    gl.uniform1i(gl.getUniformLocation(progVfx, "uSelected"), selected ? 1 : 0);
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

  // --- Render Loop (60 FPS PBR + GPU Skinning + Real-Time Multi-Layer AAA VFX + X-Ray Bones) ---
  let lastT = performance.now();
  function renderFrame(now) {
    const dt = Math.min(0.05, (now - lastT) / 1000);
    lastT = now;
    const tl = state.scene?.timeline;
    const dur = Math.max(0.2, tl?.duration || 2.4);
    if (state.turntable) state.cam.yaw += dt * 0.65;
    if (state.playing) {
      state.animTime = (state.animTime + dt) % dur;
      const scrub = $("tlScrub");
      if (scrub && document.activeElement !== scrub) scrub.value = Math.round((state.animTime / dur) * 1000);
      if ($("tlTimeLabel")) $("tlTimeLabel").textContent = `${state.animTime.toFixed(2)} / ${dur.toFixed(2)}s`;
    }

    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.floor(canvas.clientWidth * dpr));
    const h = Math.max(1, Math.floor(canvas.clientHeight * dpr));
    if (canvas.width !== w || canvas.height !== h) { canvas.width = w; canvas.height = h; }

    gl.viewport(0, 0, w, h);
    const env = envColors(state.scene?.env || "studio");
    gl.clearColor(env.bg[0], env.bg[1], env.bg[2], 1.0);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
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

    // 1. Floor Grid
    gl.useProgram(progGrid);
    gl.uniformMatrix4fv(gl.getUniformLocation(progGrid, "uVP"), false, vp);
    gl.bindVertexArray(gridObj.vao);
    gl.drawArrays(gl.LINES, 0, gridObj.count);

    // 2. Evaluate all Rig Skeletons at state.animTime
    const activeClip = state.scene?.clips?.[tl?.active_clip];
    const rigPoses = new Map();
    for (const [rid, rig] of Object.entries(state.scene?.rigs || {})) {
      rigPoses.set(rid, computeRigPose(rig, activeClip, state.animTime));
    }

    // 3. Opaque PBR Pass (with GPU Skinning!)
    gl.useProgram(progMesh);
    gl.uniformMatrix4fv(gl.getUniformLocation(progMesh, "uVP"), false, vp);
    gl.uniform3fv(gl.getUniformLocation(progMesh, "uCamPos"), eye);
    gl.uniform3fv(gl.getUniformLocation(progMesh, "uSkyTop"), env.top);
    gl.uniform3fv(gl.getUniformLocation(progMesh, "uSkyBot"), env.bot);

    const lights = state.scene?.lights || [];
    const lCount = Math.min(6, lights.length);
    const lPos = new Float32Array(24), lCol = new Float32Array(24);
    for (let i = 0; i < lCount; i++) {
      const l = lights[i], rgb = hexToRgb(l.color);
      lPos[i*4] = l.pos[0]; lPos[i*4+1] = l.pos[1]; lPos[i*4+2] = l.pos[2]; lPos[i*4+3] = l.kind === "dir" ? 1 : 0;
      lCol[i*4] = rgb[0]; lCol[i*4+1] = rgb[1]; lCol[i*4+2] = rgb[2]; lCol[i*4+3] = l.intensity ?? 1.2;
    }
    gl.uniform1i(gl.getUniformLocation(progMesh, "uLightCount"), lCount);
    gl.uniform4fv(gl.getUniformLocation(progMesh, "uLightPos"), lPos);
    gl.uniform4fv(gl.getUniformLocation(progMesh, "uLightCol"), lCol);

    const shadeIdx = { pbr: 0, clay: 1, wire: 2, normal: 3 }[state.shadeMode] ?? 0;
    const mats = state.scene?.materials || {};
    const vfxStacks = state.scene?.vfx_stacks || {};
    const objMap = new Map((state.scene?.objects || []).map((o) => [o.id, o]));
    const vfxQueue = [];

    for (const m of state.meshes) {
      const mat = mats[m.material] || { color: "#b8c0cc", roughness: 0.55, metallic: 0.1, emissive: "#000000", emissive_intensity: 0, opacity: 1, uv_scale: [1, 1] };
      const obj = objMap.get(m.id);
      const modelMat = resolveObjectMatrix(m, obj, objMap, activeClip, rigPoses, state.animTime);

      if (mat.vfx && vfxStacks[mat.vfx] && shadeIdx === 0) {
        vfxQueue.push({ m, mat, stack: vfxStacks[mat.vfx], modelMat });
        continue;
      }

      const rp = m.rigName ? rigPoses.get(m.rigName) : null;
      gl.uniform1i(gl.getUniformLocation(progMesh, "uSkinned"), rp ? 1 : 0);
      if (rp) gl.uniformMatrix4fv(gl.getUniformLocation(progMesh, "uBoneMats"), false, rp.skinFlat);

      gl.uniformMatrix4fv(gl.getUniformLocation(progMesh, "uModel"), false, modelMat);
      gl.uniform3fv(gl.getUniformLocation(progMesh, "uColor"), hexToRgb(mat.color));
      gl.uniform3fv(gl.getUniformLocation(progMesh, "uEmissive"), hexToRgb(mat.emissive));
      gl.uniform1f(gl.getUniformLocation(progMesh, "uEmissiveInt"), mat.emissive_intensity || 0);
      gl.uniform1f(gl.getUniformLocation(progMesh, "uRough"), mat.roughness ?? 0.55);
      gl.uniform1f(gl.getUniformLocation(progMesh, "uMetal"), mat.metallic ?? 0.1);
      const effOp = (mat.transmission || 0) > 0.05 ? Math.max(0.22, 1.0 - mat.transmission * 0.72) : (mat.opacity ?? 1.0);
      gl.uniform1f(gl.getUniformLocation(progMesh, "uOpacity"), effOp);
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

    // 4. AAA Layered VFX Pass (Additive / Alpha, Depth-Tested, No Depth Write!)
    if (vfxQueue.length > 0) {
      gl.useProgram(progVfx);
      gl.uniformMatrix4fv(gl.getUniformLocation(progVfx, "uVP"), false, vp);
      gl.depthMask(false);
      for (const item of vfxQueue) {
        const isAdd = (item.mat.blend || item.stack.blend) !== "alpha";
        gl.blendFunc(gl.SRC_ALPHA, isAdd ? gl.ONE : gl.ONE_MINUS_SRC_ALPHA);
        const rp = item.m.rigName ? rigPoses.get(item.m.rigName) : null;
        gl.uniform1i(gl.getUniformLocation(progVfx, "uSkinned"), rp ? 1 : 0);
        if (rp) gl.uniformMatrix4fv(gl.getUniformLocation(progVfx, "uBoneMats"), false, rp.skinFlat);
        gl.uniformMatrix4fv(gl.getUniformLocation(progVfx, "uModel"), false, item.modelMat);
        uploadVfxUniforms(item.stack, state.animTime, item.m.id === state.selectedId);
        gl.bindVertexArray(item.m.vao);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, item.m.ibo);
        gl.drawElements(gl.TRIANGLES, item.m.iCount, gl.UNSIGNED_INT, 0);
      }
      gl.depthMask(true);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    }

    // 4B. Real-Time 3D Physics Particles Pass
    const emitters = state.scene?.emitters || [];
    if (emitters.length > 0 && shadeIdx === 0) {
      gl.useProgram(progPart);
      gl.uniformMatrix4fv(gl.getUniformLocation(progPart, "uVP"), false, vp);
      gl.uniform1f(gl.getUniformLocation(progPart, "uProjScale"), h / Math.tan((state.cam.fov * Math.PI) / 360));
      gl.depthMask(false);
      gl.bindVertexArray(partVao);
      for (const em of emitters) {
        const pts = evalEmitterJS(em, state.animTime);
        if (!pts.length) continue;
        gl.blendFunc(gl.SRC_ALPHA, em.blend === "alpha" ? gl.ONE_MINUS_SRC_ALPHA : gl.ONE);
        const pArr = new Float32Array(pts.length * 3), cArr = new Float32Array(pts.length * 4), sArr = new Float32Array(pts.length);
        for (let k = 0; k < pts.length; k++) {
          pArr[k*3] = pts[k].pos[0]; pArr[k*3+1] = pts[k].pos[1]; pArr[k*3+2] = pts[k].pos[2];
          cArr[k*4] = pts[k].col[0]; cArr[k*4+1] = pts[k].col[1]; cArr[k*4+2] = pts[k].col[2]; cArr[k*4+3] = pts[k].col[3];
          sArr[k] = pts[k].sz;
        }
        gl.bindBuffer(gl.ARRAY_BUFFER, partPosBuf); gl.bufferData(gl.ARRAY_BUFFER, pArr, gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ARRAY_BUFFER, partColBuf); gl.bufferData(gl.ARRAY_BUFFER, cArr, gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ARRAY_BUFFER, partSzBuf); gl.bufferData(gl.ARRAY_BUFFER, sArr, gl.DYNAMIC_DRAW);
        gl.drawArrays(gl.POINTS, 0, pts.length);
      }
      gl.depthMask(true);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    }

    // 4C. 3D Overlays: Collider Wireframes + Socket Crosshairs + Selected Object RGB Transform Gizmo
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
          const L = 0.65;
          pushLine(orig, [orig[0]+L, orig[1], orig[2]], [1, 0.25, 0.25]);
          pushLine(orig, [orig[0], orig[1]+L, orig[2]], [0.25, 1, 0.35]);
          pushLine(orig, [orig[0], orig[1], orig[2]+L], [0.25, 0.6, 1]);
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
        gl.uniformMatrix4fv(gl.getUniformLocation(progGrid, "uVP"), false, vp);
        gl.bindVertexArray(boneVao);
        gl.bindBuffer(gl.ARRAY_BUFFER, bonePosBuf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(gPos), gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ARRAY_BUFFER, boneColBuf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(gCol), gl.DYNAMIC_DRAW);
        gl.drawArrays(gl.LINES, 0, gPos.length / 3);
        gl.enable(gl.DEPTH_TEST);
      }
    }

    // 5. X-Ray Skeleton Bone Overlay
    if (state.showBones && rigPoses.size > 0) {
      const bPos = [], bCol = [];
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
        gl.uniformMatrix4fv(gl.getUniformLocation(progGrid, "uVP"), false, vp);
        gl.bindVertexArray(boneVao);
        gl.bindBuffer(gl.ARRAY_BUFFER, bonePosBuf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(bPos), gl.DYNAMIC_DRAW);
        gl.bindBuffer(gl.ARRAY_BUFFER, boneColBuf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(bCol), gl.DYNAMIC_DRAW);
        gl.drawArrays(gl.LINES, 0, bPos.length / 3);
        gl.enable(gl.DEPTH_TEST);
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
    const pNear = unproj(-1), pFar = unproj(1);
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

  // --- Mouse & Camera Controls ---
  let dragMode = null, prevX = 0, prevY = 0, downX = 0, downY = 0, lastMouseX = 0, lastMouseY = 0;
  canvas.addEventListener("contextmenu", (e) => e.preventDefault());
  canvas.addEventListener("mousedown", (e) => {
    if (state.modal) { if (e.button === 0) commitModal(); else cancelModal(); return; }
    downX = prevX = e.clientX; downY = prevY = e.clientY;
    dragMode = (e.button === 2 || e.button === 1 || e.shiftKey) ? "pan" : "orbit";
  });
  window.addEventListener("mouseup", (e) => {
    if (dragMode && Math.hypot(e.clientX - downX, e.clientY - downY) < 4 && e.button === 0) pickAt(e.clientX, e.clientY);
    dragMode = null;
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

    // Timeline bar sync
    const tl = s.timeline || { duration: 2.4, active_clip: "main" };
    $("tlDur").value = Number(tl.duration || 2.4).toFixed(1);
    const clipKeys = Object.keys(s.clips || {});
    const clipSel = $("tlClipSelect");
    clipSel.innerHTML = clipKeys.length
      ? clipKeys.map((k) => `<option value="${k}">${k}</option>`).join("")
      : `<option value="main">main</option>`;
    if (clipKeys.includes(tl.active_clip)) clipSel.value = tl.active_clip;

    // Outliner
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

    // Materials list
    const mlist = $("materialList");
    const matKeys = Object.keys(s.materials || {});
    mlist.innerHTML = "";
    for (const mk of matKeys) {
      const mat = s.materials[mk];
      const div = document.createElement("div");
      div.className = "list-item";
      const tag = mat.vfx ? `vfx:${mat.vfx}` : (mat.texture ? mat.texture.kind : "pbr");
      div.innerHTML = `<span class="swatch" style="background:${mat.color}"></span><span class="name">${mk}</span><span class="kind">${tag}</span>`;
      div.onclick = () => {
        if (mat.vfx) { state.selectedVfx = mat.vfx; renderVfxUI(); switchTab("vfx"); }
        else { $("texMatSelect").value = mk; loadMatEditor(mk); switchTab("mat"); }
      };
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
      if ($("inpObjCol")) $("inpObjCol").value = selObj.collider || "none";
      $("activeModList").innerHTML = selObj.mods.length
        ? selObj.mods.map((md) => `<div class="mod-chip"><span>${md}</span></div>`).join("")
        : `<div class="muted">No modifiers</div>`;
      if ($("objMorphList")) {
        const ms = selObj.morphs || [];
        $("objMorphList").innerHTML = ms.length
          ? ms.map((mp) => `<div class="mod-chip"><span>morph: ${mp.name} (${mp.kind} ${mp.amount})</span></div>`).join("")
          : "";
      }
    } else {
      $("objInspectorEmpty").classList.remove("hidden"); $("objInspector").classList.add("hidden");
      $("modEmpty").classList.remove("hidden"); $("modPanel").classList.add("hidden");
    }
    if ($("texMatSelect").value) loadMatEditor($("texMatSelect").value);
    renderVfxUI();
    renderRigUI();
  }

  // --- AAA VFX Layer Stack Studio UI ---
  function renderVfxUI() {
    const stacks = state.scene?.vfx_stacks || {};
    const keys = Object.keys(stacks);
    const sel = $("vfxStackSelect");
    sel.innerHTML = keys.length
      ? keys.map((k) => `<option value="${k}">${k}</option>`).join("")
      : `<option value="">(no VFX stack)</option>`;
    if (!keys.includes(state.selectedVfx)) state.selectedVfx = keys[0] || null;
    if (state.selectedVfx) sel.value = state.selectedVfx;

    const stack = state.selectedVfx ? stacks[state.selectedVfx] : null;
    const list = $("vfxLayerList");
    list.innerHTML = "";
    if (!stack) {
      $("vfxPreviewImg").removeAttribute("src");
      $("vfxLayerEditor").classList.add("hidden");
      list.innerHTML = `<div class="empty-msg">Click + VFX or Load a template.</div>`;
      return;
    }

    $("vfxStackBlend").value = stack.blend || "add";
    $("vfxStackDur").value = Number(stack.duration || 2.2).toFixed(1);
    $("vfxPreviewImg").src = `/api/vfx/preview.png?name=${encodeURIComponent(stack.id)}&t=${(state.animTime % (stack.duration || 2.2)).toFixed(2)}&res=128&v=${state.scene.version}`;

    const layers = stack.layers || [];
    if (!layers.some((l) => l.id === state.selectedVfxLayer)) state.selectedVfxLayer = layers[0]?.id || null;

    for (const l of layers) {
      const row = document.createElement("div");
      row.className = "vfx-layer-row" + (l.id === state.selectedVfxLayer ? " selected" : "") + (l.enabled === false ? " off" : "");
      const intTag = l.interval > 0 ? `@${l.interval}s` : (l.dur > 0 ? `${l.dur}s` : "loop");
      row.innerHTML = `<span class="ltag">${l.blend}</span><span class="lname">${l.id} (${l.pattern})</span><span class="ltag">${intTag}</span>`;
      const mkBtn = (txt, fn) => {
        const b = document.createElement("button");
        b.className = "icon-btn"; b.textContent = txt;
        b.onclick = (e) => { e.stopPropagation(); fn(); };
        row.appendChild(b);
      };
      mkBtn(l.enabled === false ? "-" : "O", () => execDsl(`vfx ${stack.id} toggle ${l.id}`, false));
      mkBtn("^", () => execDsl(`vfx ${stack.id} move ${l.id} up`, false));
      mkBtn("x", () => execDsl(`vfx ${stack.id} del ${l.id}`, false));
      row.onclick = () => { state.selectedVfxLayer = l.id; renderVfxUI(); };
      list.appendChild(row);
    }

    const editL = layers.find((l) => l.id === state.selectedVfxLayer);
    if (editL) {
      $("vfxLayerEditor").classList.remove("hidden");
      $("vfxEditLid").textContent = editL.id;
      $("vfxPat").value = editL.pattern;
      $("vfxBlend").value = editL.blend;
      $("vfxC1").value = editL.c1.slice(0, 7);
      $("vfxC2").value = editL.c2.slice(0, 7);
      $("vfxPolar").checked = !!editL.polar;
      $("vfxSu").value = editL.scale[0]; $("vfxSv").value = editL.scale[1];
      $("vfxPu").value = editL.pan[0]; $("vfxPv").value = editL.pan[1];
      $("vfxRot").value = editL.rot; $("vfxWarp").value = editL.warp;
      $("vfxStart").value = editL.start; $("vfxDur").value = editL.dur;
      $("vfxInterval").value = editL.interval; $("vfxErode").value = editL.erode;
      $("vfxEdge").value = editL.edge_glow; $("vfxInt").value = editL.intensity;
      $("vfxOp").value = editL.opacity; $("vfxSeed").value = editL.seed;
    } else {
      $("vfxLayerEditor").classList.add("hidden");
    }

    // 3D Particle Emitters list
    const emList = $("emitterList");
    if (emList) {
      const ems = state.scene?.emitters || [];
      emList.innerHTML = "";
      for (const em of ems) {
        const r = document.createElement("div");
        r.className = "vfx-layer-row";
        r.innerHTML = `<span class="ltag">${em.shape}</span><span class="lname">${em.id} (${em.count}p)</span><span class="ltag">${em.interval > 0 ? `@${em.interval}s` : "flow"}</span>`;
        const del = document.createElement("button");
        del.className = "icon-btn"; del.textContent = "x";
        del.onclick = () => execDsl(`emitter del ${em.id}`, false);
        r.appendChild(del);
        emList.appendChild(r);
      }
    }
  }

  // --- Character Rig & Pose Studio UI ---
  function renderRigUI() {
    const rigs = state.scene?.rigs || {};
    const keys = Object.keys(rigs);
    const sel = $("rigSelect");
    sel.innerHTML = keys.length
      ? keys.map((k) => `<option value="${k}">${k} (${rigs[k].bones.length}b)</option>`).join("")
      : `<option value="">(no rig)</option>`;
    if (!keys.includes(state.selectedRig)) state.selectedRig = keys[0] || null;
    if (state.selectedRig) sel.value = state.selectedRig;

    const rig = state.selectedRig ? rigs[state.selectedRig] : null;
    const blist = $("boneList");
    blist.innerHTML = "";
    if (!rig) {
      $("boneEditor").classList.add("hidden");
      blist.innerHTML = `<div class="empty-msg">Click + Humanoid or + Quadruped.</div>`;
      return;
    }
    if (!rig.bones.some((b) => b.name === state.selectedBone)) state.selectedBone = rig.bones[0]?.name || null;

    for (const b of rig.bones) {
      const div = document.createElement("div");
      div.className = "bone-item" + (b.name === state.selectedBone ? " selected" : "");
      div.innerHTML = `<span>${b.parent ? "  |- " : ""}${b.name}</span><span class="muted">${b.rot.map((v) => Math.round(v)).join(",")}</span>`;
      div.onclick = () => { state.selectedBone = b.name; renderRigUI(); };
      blist.appendChild(div);
    }

    const bone = rig.bones.find((b) => b.name === state.selectedBone);
    if (bone) {
      $("boneEditor").classList.remove("hidden");
      $("poseBoneName").textContent = bone.name;
      $("boneRx").value = bone.rot[0]; $("valBoneRx").textContent = Math.round(bone.rot[0]);
      $("boneRy").value = bone.rot[1]; $("valBoneRy").textContent = Math.round(bone.rot[1]);
      $("boneRz").value = bone.rot[2]; $("valBoneRz").textContent = Math.round(bone.rot[2]);
    } else {
      $("boneEditor").classList.add("hidden");
    }
  }

  function loadMatEditor(matId) {
    const mat = state.scene?.materials?.[matId];
    if (!mat) return;
    $("matColor").value = mat.color?.startsWith("#") ? mat.color.slice(0, 7) : "#b8c0cc";
    $("matEmissive").value = mat.emissive?.startsWith("#") ? mat.emissive.slice(0, 7) : "#000000";
    $("matRough").value = mat.roughness; $("valRough").textContent = Number(mat.roughness).toFixed(2);
    $("matMetal").value = mat.metallic; $("valMetal").textContent = Number(mat.metallic).toFixed(2);
    $("matEmInt").value = mat.emissive_intensity; $("valEmInt").textContent = Number(mat.emissive_intensity).toFixed(2);
    if ($("matTransm")) { $("matTransm").value = mat.transmission || 0; $("valTransm").textContent = Number(mat.transmission || 0).toFixed(2); }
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
    if (kind.startsWith("vfx_")) cmd = `${kind} ${id} @0,1.0,0`;
    state.selectedId = id;
    execDsl(cmd);
    e.target.value = "";
  });

  $("presetSelect").addEventListener("change", (e) => {
    if (!e.target.value) return;
    const pname = e.target.value;
    state.selectedId = null;
    execDsl(`preset ${pname}`).then(() => {
      $("dslInput").value = state.dsl;
      syncCameraFromScene();
      if (pname.startsWith("vfx_")) switchTab("vfx");
      if (pname.includes("rig")) switchTab("rig");
    });
    e.target.value = "";
  });

  $("envSelect").addEventListener("change", (e) => execDsl(`env ${e.target.value}`, false));
  $("btnUndo").onclick = () => execDsl("undo", false);
  $("btnRedo").onclick = () => execDsl("redo", false);
  $("btnGroundAll").onclick = () => execDsl("ground all", false);
  $("btnClear").onclick = () => { state.selectedId = null; execDsl("clear"); };

  $("btnExpGodot").onclick = () => window.open("/api/export/godot?name=meshforge_godot");
  $("btnExpUnreal").onclick = () => window.open("/api/export/unreal?name=meshforge_ue5");
  $("btnExpRoblox").onclick = () => window.open("/api/export/roblox?name=meshforge_roblox");
  $("btnSyncGame").onclick = async () => {
    const dir = $("syncDir").value.trim();
    const engine = $("syncEngine").value;
    if (!dir) { $("dslLog").textContent = "Enter target game folder path first (e.g. C:\\MyGame\\assets\\hero)."; return; }
    const res = await fetch("/api/export/sync", {
      method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ engine, dir, name: "meshforge_asset" }),
    });
    const j = await res.json();
    $("dslLog").textContent = j.ok
      ? `SYNCED ${j.engine.toUpperCase()} -> ${j.dir} (${j.bytes} bytes)`
      : `Sync error: ${j.error}`;
  };
  $("btnExpGlb").onclick = () => window.open("/api/export/glb");
  $("btnExpObj").onclick = () => window.open("/api/export/obj");
  $("btnExpStl").onclick = () => window.open("/api/export/stl");
  $("btnExpPng").onclick = () => window.open("/api/render.png?res=1024&quality=high");
  $("btnExpHd").onclick = () => window.open("/api/pathtrace.png?res=1280&samples=56&quality=high");
  $("btnExpSheet").onclick = () => window.open("/api/render-sheet.png?res=768");
  $("btnExpDsl").onclick = () => window.open("/api/export/mforge");

  $("btnRunDsl").onclick = () => { const code = $("dslInput").value.trim(); if (code) execDsl(code); };
  $("dslInput").addEventListener("keydown", (e) => { if (e.ctrlKey && e.key === "Enter") { e.preventDefault(); $("btnRunDsl").click(); } });
  $("btnLoadDsl").onclick = () => { $("dslInput").value = state.dsl; };
  $("btnCopySpec").onclick = () => { navigator.clipboard?.writeText(state.spec); $("dslLog").textContent = "Copied MeshForge Micro-DSL Spec!"; };
  $("btnCopySummary").onclick = () => { navigator.clipboard?.writeText(state.summary); $("dslLog").textContent = "Copied compact scene summary!"; };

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
    execDsl(`key ${o.id} pos ${t} ${o.pos.join(",")}; key ${o.id} rot ${t} ${o.rot.join(",")}; key ${o.id} scale ${t} ${o.scale.join(",")}`);
  };
  $("btnKeyBone").onclick = () => {
    if (!state.selectedRig || !state.selectedBone) return;
    const rx = $("boneRx").value, ry = $("boneRy").value, rz = $("boneRz").value;
    execDsl(`key ${state.selectedRig}:${state.selectedBone} rot ${state.animTime.toFixed(2)} ${rx},${ry},${rz}`);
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
    const cmd = `vfx ${state.selectedVfx} set ${state.selectedVfxLayer} pattern=${$("vfxPat").value} blend=${$("vfxBlend").value} c1=${$("vfxC1").value} c2=${$("vfxC2").value} polar=${$("vfxPolar").checked ? 1 : 0} scale=${$("vfxSu").value},${$("vfxSv").value} pan=${$("vfxPu").value},${$("vfxPv").value} rot=${$("vfxRot").value} warp=${$("vfxWarp").value} start=${$("vfxStart").value} dur=${$("vfxDur").value} interval=${$("vfxInterval").value} erode=${$("vfxErode").value} edge=${$("vfxEdge").value} i=${$("vfxInt").value} o=${$("vfxOp").value} seed=${$("vfxSeed").value}`;
    execDsl(cmd, false);
  };

  // Character Rig & Pose Events
  $("btnShowBones").onclick = (e) => { state.showBones = !state.showBones; e.target.classList.toggle("active", state.showBones); };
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
  ["boneRx", "boneRy", "boneRz"].forEach((id) => {
    $(id).addEventListener("input", () => {
      $("valBoneRx").textContent = $("boneRx").value;
      $("valBoneRy").textContent = $("boneRy").value;
      $("valBoneRz").textContent = $("boneRz").value;
      // Instant live preview on local scene state before committing!
      const rig = state.scene?.rigs?.[state.selectedRig];
      const bone = rig?.bones?.find((b) => b.name === state.selectedBone);
      if (bone) bone.rot = [Number($("boneRx").value), Number($("boneRy").value), Number($("boneRz").value)];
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
    ev.onmessage = () => refreshScene();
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

  // 4. Sculpt Brush Quick-Stamp Buttons
  document.querySelectorAll("[data-brush]").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (!state.selectedId) return;
      const obj = state.scene?.objects?.find((o) => o.id === state.selectedId);
      const p = obj ? obj.pos : [0, 0.5, 0];
      execDsl(`brush ${state.selectedId} ${btn.dataset.brush} @${p[0].toFixed(2)},${(p[1] + 0.25).toFixed(2)},${p[2].toFixed(2)} r=0.45 s=0.09`, false);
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

  // 6. Visual Preset Gallery Modal
  $("btnOpenGallery")?.addEventListener("click", () => $("presetModal")?.classList.remove("hidden"));
  $("btnCloseGallery")?.addEventListener("click", () => $("presetModal")?.classList.add("hidden"));
  $("presetModal")?.addEventListener("click", (e) => { if (e.target.id === "presetModal") $("presetModal").classList.add("hidden"); });

  // 7. Live In-App HD Render Studio Modal
  async function runInAppRender(pt) {
    const status = $("renderStatus");
    const img = $("renderModalImg");
    const dl = $("btnRenderDownload");
    if (!status || !img) return;
    status.textContent = pt ? "Path Tracing 720p (24 spp, BVH + Denoiser)..." : "Rendering Fast GGX + Clearcoat (720p)...";
    const t0 = performance.now();
    const url = pt ? `/api/render.png?res=720&pathtrace=1&samples=24&_=${Date.now()}` : `/api/render.png?res=720&_=${Date.now()}`;
    try {
      const resp = await fetch(url);
      const blob = await resp.blob();
      const objUrl = URL.createObjectURL(blob);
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
        card.innerHTML = `<div class="pc-name">${p.name}</div><div class="pc-desc">${p.desc}</div>`;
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
})();

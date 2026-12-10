// MeshForge Studio — State, Escaping & Matrix/Rig Math
const $ = (id) => document.getElementById(id);

const escHtml = (s) =>
  String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

const safeCssColor = (c) => (/^#[0-9a-fA-F]{3,8}$/.test(String(c || "").trim()) ? String(c).trim() : "#b8c0cc");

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
  animSpeed: 1.0,
  animLoop: true,
  autoKey: false,
  keyEase: "smooth",
  lastRigPoses: null,
  activeSculptBrush: null,
  sculptSymX: true,
  shadowsEnabled: true,
  onionSkin: false,
  gizmoOrigin: null,
  gizmoDrag: false,
  cam: { yaw: 0.72, pitch: 0.45, dist: 6.2, target: [0, 1.1, 0], fov: 45 },
  lastVP: null,
  lastEye: [4, 3, 5],
  texCache: new Map(),
  objCounter: 1,
  matCounter: 1,
  vfxCounter: 1,
  rigCounter: 1,
  modal: null,
  lastVersion: -1,
  lastVfxPreviewKey: "",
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

function ortho(l, r, b, t, n, f) {
  const rl = 1 / (r - l), tb = 1 / (t - b), fn = 1 / (f - n);
  return new Float32Array([
    2 * rl, 0, 0, 0,
    0, 2 * tb, 0, 0,
    0, 0, -2 * fn, 0,
    -(r + l) * rl, -(t + b) * tb, -(f + n) * fn, 1,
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

// --- Keyframe Clip Sampling & Skeleton Evaluation (Matches Rust anim.rs 1:1!) ---
function evalEase(ease, u) {
  const x = Math.max(0, Math.min(1, u));
  const e = (ease || "linear").toLowerCase();
  if (e === "step") return x < 1 ? 0 : 1;
  if (e === "ease_in" || e === "in") return x * x * x;
  if (e === "ease_out" || e === "out") return 1 - Math.pow(1 - x, 3);
  if (e === "snap") return 1 - Math.pow(1 - x, 5);
  if (e === "overshoot" || e === "elastic") {
    const c1 = 1.70158, c3 = c1 + 1;
    return 1 + c3 * Math.pow(x - 1, 3) + c1 * Math.pow(x - 1, 2);
  }
  if (e === "bounce") {
    if (x < 0.7) return Math.pow(x / 0.7, 2);
    const b = (x - 0.85) / 0.15;
    return 1 - 0.12 * Math.max(0, 1 - b * b);
  }
  if (e === "smooth" || e === "ease" || e === "cubic" || e === "spline") return x * x * (3 - 2 * x);
  return x;
}

function getClipTrackMap(clip) {
  if (!clip || !clip.tracks) return null;
  if (!clip._trackMap) {
    const m = new Map();
    for (const tr of clip.tracks) {
      m.set(`${tr.target}\0${tr.prop}`, tr);
    }
    clip._trackMap = m;
  }
  return clip._trackMap;
}

function sampleClipTarget(clip, target, prop, t) {
  const tmap = getClipTrackMap(clip);
  if (!tmap) return null;
  const tr = tmap.get(`${target}\0${prop}`);
  if (!tr || !tr.keys || !tr.keys.length) return null;
  const keys = tr.keys;
  const n = keys.length;
  if (n === 1 || t <= keys[0].time) return keys[0].value;
  const last = keys[n - 1];
  if (t >= last.time) return last.value;
  const isLoop =
    Math.abs(keys[0].value[0] - last.value[0]) < 1e-2 &&
    Math.abs(keys[0].value[1] - last.value[1]) < 1e-2 &&
    Math.abs(keys[0].value[2] - last.value[2]) < 1e-2;
  for (let i = 0; i < n - 1; i++) {
    const k0 = keys[i], k1 = keys[i + 1];
    if (t >= k0.time && t <= k1.time) {
      const u = Math.max(0, Math.min(1, (t - k0.time) / Math.max(1e-6, k1.time - k0.time)));
      const eName = (k0.ease || "linear").toLowerCase();
      if (n >= 3 && (eName === "smooth" || eName === "spline" || eName === "cubic")) {
        const p0 = i > 0 ? keys[i - 1].value : (isLoop ? keys[n - 2].value : k0.value);
        const p1 = k0.value, p2 = k1.value;
        const p3 = i + 2 < n ? keys[i + 2].value : (isLoop ? keys[1].value : k1.value);
        const u2 = u * u, u3 = u2 * u;
        const cr = (a, b, c, d) =>
          0.5 * ((2 * b) + (-a + c) * u + (2 * a - 5 * b + 4 * c - d) * u2 + (-a + 3 * b - 3 * c + d) * u3);
        return [cr(p0[0], p1[0], p2[0], p3[0]), cr(p0[1], p1[1], p2[1], p3[1]), cr(p0[2], p1[2], p2[2], p3[2])];
      }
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


// MeshForge Studio — WebGL2 Shaders & Uniform Cache
// --- WebGL2 Setup ---
const canvas = $("glCanvas");
const gl = canvas.getContext("webgl2", { antialias: true, preserveDrawingBuffer: true });
if (!gl) { $("dslLog").textContent = "WebGL2 not supported."; throw new Error("WebGL2 not supported"); }

function compileShader(type, src) {
  const s = gl.createShader(type);
  gl.shaderSource(s, src);
  gl.compileShader(s);
  if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s));
  return s;
}
function makeProgram(vs, fs) {
  const p = gl.createProgram();
  const sv = compileShader(gl.VERTEX_SHADER, vs);
  const sf = compileShader(gl.FRAGMENT_SHADER, fs);
  gl.attachShader(p, sv);
  gl.attachShader(p, sf);
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) console.error(gl.getProgramInfoLog(p));
  gl.deleteShader(sv);
  gl.deleteShader(sf);
  return p;
}
function cacheUniforms(prog, names) {
  const out = {};
  for (const n of names) out[n] = gl.getUniformLocation(prog, n);
  return out;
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
uniform mat4 uLightVP;
uniform mat4 uModel;
uniform int uSkinned;
uniform mat4 uBoneMats[32];
uniform float uOutlineWidth;
out vec3 vWorldPos;
out vec3 vNorm;
out vec2 vUv;
out vec4 vLightPos;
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
  if (uOutlineWidth > 0.0001) {
    wp.xyz += wn * uOutlineWidth;
  }
  vWorldPos = wp.xyz;
  vNorm = wn;
  vUv = aUv;
  vLightPos = uLightVP * wp;
  gl_Position = uVP * wp;
}`;

const meshFS = `#version 300 es
precision highp float;
in vec3 vWorldPos;
in vec3 vNorm;
in vec2 vUv;
in vec4 vLightPos;
uniform vec3 uCamPos;
uniform sampler2D uShadowMap;
uniform int uHasShadow;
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
uniform int uMatShade; // 0:pbr 1:toon 2:unlit 3:ink-outline
uniform int uSelected;
uniform vec3 uSkyTop;
uniform vec3 uSkyBot;
uniform int uLightCount;
uniform vec4 uLightPos[6];
uniform vec4 uLightCol[6];
out vec4 fragColor;

void main() {
  if (uMatShade == 3) {
    fragColor = vec4(0.03, 0.03, 0.05, 1.0);
    return;
  }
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

  if (uShadeMode == 0 && uMatShade == 2) {
    vec3 flatCol = albedo + uEmissive * uEmissiveInt;
    if (uSelected == 1) flatCol = mix(flatCol, vec3(1.0, 0.55, 0.1), 0.18);
    fragColor = vec4(clamp(flatCol, 0.0, 1.0), uOpacity);
    return;
  }
  vec3 V = normalize(uCamPos - vWorldPos);
  if (uShadeMode == 0 && uMatShade == 1) {
    vec3 L0 = uLightCount > 0 ? normalize(uLightPos[0].w > 0.5 ? uLightPos[0].xyz : (uLightPos[0].xyz - vWorldPos)) : normalize(vec3(0.5, 0.8, 0.5));
    float d = max(dot(N, L0), 0.0);
    float band = d > 0.62 ? 1.08 : (d > 0.25 ? 0.76 : 0.44);
    float rim = pow(1.0 - max(dot(N, V), 0.0), 3.2) * 0.25;
    vec3 c = albedo * band + vec3(rim) + uEmissive * uEmissiveInt;
    if (uSelected == 1) c = mix(c, vec3(1.0, 0.55, 0.1), 0.2);
    fragColor = vec4(clamp(c, 0.0, 1.0), uOpacity);
    return;
  }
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
    float shVis = 1.0;
    if (i == 0 && uHasShadow == 1) {
      vec3 sc = (vLightPos.xyz / max(vLightPos.w, 0.0001)) * 0.5 + 0.5;
      if (sc.x > 0.01 && sc.x < 0.99 && sc.y > 0.01 && sc.y < 0.99 && sc.z < 0.995) {
        float bias = max(0.0025, 0.007 * (1.0 - ndl));
        float lit = 0.0;
        for (int sx = -1; sx <= 1; sx++) {
          for (int sy = -1; sy <= 1; sy++) {
            float dMap = texture(uShadowMap, sc.xy + vec2(float(sx), float(sy)) * (1.0 / 1024.0)).r;
            lit += (sc.z - bias <= dMap) ? 1.0 : 0.22;
          }
        }
        shVis = lit / 9.0;
      }
    }
    col += (kD * albedo / 3.14159 + spec) * pow(uLightCol[i].rgb, vec3(2.2)) * atten * ndl * shVis;
  }

  if (uShadeMode == 0) col += pow(uEmissive, vec3(2.2)) * uEmissiveInt * 2.2;
  if (uSelected == 1) col += vec3(1.0, 0.45, 0.05) * (0.14 + pow(1.0 - ndv, 3.0) * 0.6);

  col *= 1.1;
  col = clamp((col * (2.51 * col + 0.03)) / (col * (2.43 * col + 0.59) + 0.14), 0.0, 1.0);
  col = pow(col, vec3(1.0 / 2.2));
  fragColor = vec4(col, uOpacity);
}`;

// AAA Real-Time GPU Multi-Layer VFX Shader (23 procedural patterns, rotated FBM, curl, blackbody, c3, Sakuga cel-bands & Fresnel!)
const vfxFS = `#version 300 es
precision highp float;
in vec3 vWorldPos;
in vec3 vNorm;
in vec2 vUv;
uniform vec3 uCamPos;
uniform float uFresnel;
uniform float uMatOpacity;
uniform float uTime;
uniform float uStackDur;
uniform int uLayerCount;
uniform int uPat[8];       // 0..22 full Rust parity
uniform int uBlend[8];     // 0:add 1:alpha 2:mul 3:screen 4:erode 5:distort
uniform vec3 uC1[8];
uniform vec3 uC2[8];
uniform vec3 uC3[8];       // negative x = none
uniform vec4 uScalePan[8]; // sx, sy, px, py
uniform vec4 uRpwSeed[8];  // rot, polar, warp, seed
uniform vec4 uTimeEnv[8];  // start, dur, interval, fadeIn
uniform vec4 uEio[8];      // erode, edgeGlow, intensity, opacity
uniform vec4 uExtra[8];    // blackbody, cel, contrast, curl
uniform vec4 uExtra2[8];   // fadeOut, tile, rim, 0
uniform int uSelected;
out vec4 fragColor;

float hash21(vec2 p, float seed) {
  p = fract(p * vec2(123.34 + seed * 1.17, 456.21 - seed * 0.73));
  p += dot(p, p + 45.32 + seed);
  return fract(p.x * p.y);
}
float vnoise(vec2 p, float seed) {
  vec2 i = floor(p), f = fract(p);
  vec2 u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  float a = hash21(i, seed);
  float b = hash21(i + vec2(1.0, 0.0), seed);
  float c = hash21(i + vec2(0.0, 1.0), seed);
  float d = hash21(i + vec2(1.0, 1.0), seed);
  return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}
float fbm(vec2 p, float seed) {
  float s = 0.0, a = 0.5;
  mat2 rotM = mat2(0.8, 0.6, -0.6, 0.8);
  for (int i = 0; i < 4; i++) {
    s += vnoise(p, seed + float(i) * 19.0) * a;
    p = rotM * p * 2.02 + vec2(11.7, -7.3);
    a *= 0.5;
  }
  return s / 0.9375;
}
float ridged(vec2 p, float seed) {
  float s = 0.0, a = 0.55, norm = 0.0;
  mat2 rotM = mat2(0.8, 0.6, -0.6, 0.8);
  for (int i = 0; i < 4; i++) {
    float n = 1.0 - abs(vnoise(p, seed + float(i) * 29.0) * 2.0 - 1.0);
    s += n * n * a;
    norm += a;
    p = rotM * p * 2.08 + vec2(5.3, 9.1);
    a *= 0.5;
  }
  return s / norm;
}
vec2 curl2d(vec2 p, float seed) {
  float e = 0.08;
  float npy = fbm(p + vec2(0.0, e), seed);
  float nmy = fbm(p - vec2(0.0, e), seed);
  float npx = fbm(p + vec2(e, 0.0), seed);
  float nmx = fbm(p - vec2(e, 0.0), seed);
  return vec2(npy - nmy, -(npx - nmx)) * (0.5 / e);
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
float boltZig(float v, float segs, float seed) {
  float s = v * segs;
  float i0 = floor(s), f = s - i0;
  float h0 = hash21(vec2(i0, 17.0), seed) * 2.0 - 1.0;
  float h1 = hash21(vec2(i0 + 1.0, 17.0), seed) * 2.0 - 1.0;
  return mix(h0, h1, f);
}

float evalPattern(int pat, vec2 rawUv, vec2 sp, vec2 pan, float rot, float polar, float warp, float curlK, float seed, float t, float localU, float hasDur, vec2 extWarp) {
  if (pat == 11) return clamp(1.0 - rawUv.y, 0.0, 1.0);
  if (pat == 12) { // bolt
    float tick = floor(t * 14.0);
    float sb = seed * 31.0 + tick * 17.0;
    float pin = clamp(sin(rawUv.y * 3.1415926), 0.0, 1.0);
    float mx = 0.5 + (boltZig(rawUv.y, 7.0, sb) * 0.16 + boltZig(rawUv.y, 17.0, sb + 53.0) * 0.055) * (0.25 + 0.75 * pin);
    float dm = abs(rawUv.x - mx);
    float core = pow(1.0 - smoothstep(0.002, 0.016, dm), 1.6);
    float halo = pow(1.0 - smoothstep(0.008, 0.048, dm), 2.4) * 0.42;
    float ef = smoothstep(0.04, 0.14, rawUv.y) * (1.0 - smoothstep(0.86, 0.96, rawUv.y));
    return clamp((core + halo) * ef, 0.0, 1.0);
  }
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
  if (curlK > 0.001) {
    s += curl2d(s * 0.72 - vec2(0.0, t * 0.45), seed + 307.0) * curlK * 0.55;
  }
  if (pat == 1) { // voronoi
    vec2 v = voronoi(s, seed);
    return clamp((1.0 - smoothstep(0.02, 0.24, v.y)) * 0.85 + pow(clamp(1.0 - v.x, 0.0, 1.0), 2.0) * 0.45, 0.0, 1.0);
  } else if (pat == 2) { // ridged / lightning
    return pow(smoothstep(0.42, 0.92, ridged(s, seed)), 1.5);
  } else if (pat == 3) { // shockwave ring
    vec2 d = uv - 0.5;
    float r = length(d) * 2.0;
    float rad = clamp(0.14 + (hasDur > 0.5 ? localU : fract(t * 0.65)) * 0.78, 0.14, 0.86);
    float wn = (fbm(s * 2.0, seed) - 0.5) * 0.032 * warp;
    float delta = r + wn - rad;
    float w = delta >= 0.0 ? 0.055 : 0.095;
    float rv = pow(1.0 - smoothstep(0.006, w, abs(delta)), 1.35);
    float hollow = smoothstep(max(rad - 0.18, 0.02), max(rad - 0.04, 0.05), r);
    return clamp(rv * hollow * (1.0 - smoothstep(0.84, 0.98, r)), 0.0, 1.0);
  } else if (pat == 4) { // radial
    return pow(max(1.0 - smoothstep(0.08, 0.92, length(uv - 0.5) * 2.0), 0.0), 1.65);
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
    vec2 q = vec2(fbm(s + vec2(1.3, 0.7 - t * 1.15), seed + 19.0) - 0.5, fbm(s + vec2(-2.1, 1.9 - t * 1.35), seed + 37.0) - 0.5);
    vec2 w = s + q * 1.85;
    float n = fbm(w, seed);
    float wisp = fbm(w * vec2(2.25, 1.85) + vec2(q.y * 1.25, -t * 1.65), seed + 7.0);
    float rg = ridged(w * vec2(1.6, 1.5) + vec2(q.x * 0.8, -t * 1.25), seed + 53.0);
    float billow = smoothstep(0.14, 0.86, n * 0.5 + wisp * 0.35 + rg * 0.32);
    float r = length(rawUv - vec2(0.5, 0.52)) * 2.0 + (n - 0.5) * 0.62 + (wisp - 0.5) * 0.44;
    return clamp(billow * (0.45 + 0.85 * rg) * max(1.0 - smoothstep(0.24, 0.98, r), 0.0) * 1.55, 0.0, 1.0);
  } else if (pat == 8) { // sparks
    float st = ridged(s * vec2(2.2, 0.45) - vec2(0.0, t * 1.4), seed);
    float fn = ridged(s * vec2(5.2, 0.8) + vec2(1.7, -t * 2.2), seed + 31.0);
    return clamp(smoothstep(0.66, 0.96, st) * smoothstep(0.45, 0.9, fn) * 1.55, 0.0, 1.0);
  } else if (pat == 9) { // hex
    vec2 h = vec2(s.x, s.y * 1.1547);
    vec2 g = h - floor(h + 0.5);
    float d = max(abs(g.x), abs(g.x) * 0.5 + abs(g.y) * 0.866);
    float pulse = 0.65 + 0.35 * sin(rawUv.y * 6.283 - t * 4.0);
    return clamp(smoothstep(0.41, 0.49, d) * pulse, 0.0, 1.0);
  } else if (pat == 10) { // scanline
    return clamp(0.25 + 0.75 * pow(sin(s.y * 6.28318) * 0.5 + 0.5, 2.0), 0.0, 1.0);
  } else if (pat == 13) { // rune
    vec2 d = uv - 0.5;
    float r = length(d) * 2.0, ang = atan(d.y, d.x) + t * 0.85;
    float r1 = 1.0 - smoothstep(0.008, 0.036, abs(r - 0.84));
    float r2 = 1.0 - smoothstep(0.006, 0.028, abs(r - 0.62));
    float r3 = 1.0 - smoothstep(0.006, 0.026, abs(r - 0.34));
    float st = 1.0 - smoothstep(0.02, 0.09, abs(r - 0.48 - 0.14 * cos(ang * 6.0)));
    float cp = pow(1.0 - smoothstep(0.0, 0.28, r), 2.0) * (0.65 + 0.35 * sin(t * 4.5));
    return clamp((r1 + r2 * 0.85 + r3 * 0.9 + st * 0.85 + cp * 0.8) * (1.0 - smoothstep(0.92, 1.0, r)), 0.0, 1.0);
  } else if (pat == 14) { // trail
    float hp = (hasDur > 0.5 ? localU : fract(t * 1.05)) * 1.18;
    float tm = smoothstep(hp - 0.78, hp - 0.05, rawUv.x) * (1.0 - smoothstep(hp - 0.03, hp + 0.06, rawUv.x));
    float tw = 0.08 + 0.36 * smoothstep(hp - 0.78, hp - 0.08, rawUv.x);
    float blade = 1.0 - smoothstep(tw * 0.25, tw, abs(rawUv.y - 0.56));
    float streaks = smoothstep(0.32, 0.82, ridged(s * vec2(3.0, 1.8), seed));
    return clamp(blade * (0.45 + 0.75 * streaks) * tm, 0.0, 1.0);
  } else if (pat == 15) { // smoke
    float n1 = fbm(s, seed);
    float n2 = fbm(s * 2.1 + vec2(n1 * 1.4, -t * 0.7), seed + 37.0);
    float r = length(rawUv - 0.5) * 2.0 + (n1 - 0.5) * 0.35;
    return clamp(smoothstep(0.24, 0.76, n1 * 0.55 + n2 * 0.55) * (1.0 - smoothstep(0.28, 0.94, r)), 0.0, 1.0);
  } else if (pat == 16) { // caustic
    vec2 v1 = voronoi(s, seed);
    vec2 v2 = voronoi(s * vec2(2.0, 1.35) - vec2(0.0, t * 0.6), seed + 29.0);
    return clamp(pow((1.0 - smoothstep(0.01, 0.14, v1.y)) * 0.7 + (1.0 - smoothstep(0.01, 0.14, v2.y)) * 0.7, 1.25), 0.0, 1.0);
  } else if (pat == 17) { // cracks
    vec2 v1 = voronoi(s, seed);
    vec2 v2 = voronoi(s * 2.0 + vec2(0.0, 3.1), seed + 41.0);
    return clamp(pow((1.0 - smoothstep(0.008, 0.11, v1.y)) + (1.0 - smoothstep(0.005, 0.08, v2.y)) * 0.55, 1.25), 0.0, 1.0);
  } else if (pat == 18) { // plasma
    float qx = fbm(s, seed);
    float qy = fbm(s + vec2(2.0, 1.3 - t * 0.8), seed + 19.0);
    float p = fbm(s + vec2(qx, qy) * 1.8 - vec2(0.0, t * 0.5), seed + 43.0);
    float r = ridged(s + vec2(qx, qy) * 1.4, seed + 71.0);
    return clamp(smoothstep(0.24, 0.84, p * 0.6 + r * 0.55), 0.0, 1.0);
  } else if (pat == 19) { // starburst
    vec2 d = uv - 0.5;
    float r = length(d) * 2.0, ang = atan(d.y, d.x) + t * 0.6;
    float spk = max(sp.x, 4.0);
    float r1 = pow(cos(ang * spk) * 0.5 + 0.5, 4.0);
    float r2 = pow(cos((ang + 0.35) * spk * 0.5) * 0.5 + 0.5, 6.0);
    float core = pow(1.0 - smoothstep(0.0, 0.34, r), 1.8);
    return clamp(core + (r1 * 0.75 + r2 * 0.55) * pow(1.0 - smoothstep(0.05, 0.96, r), 1.3), 0.0, 1.0);
  } else if (pat == 20) { // ink splatter
    vec2 fl = curl2d(s * 0.85 - vec2(0.0, t * 0.6), seed + 79.0);
    vec2 ix = s + fl * 0.65;
    float base = fbm(ix, seed);
    float drops = 1.0 - smoothstep(0.05, 0.24, voronoi(ix * 1.4, seed + 17.0).y);
    return smoothstep(0.46, 0.58, base * 0.72 + drops * 0.42);
  } else if (pat == 21) { // wisps
    float n1 = ridged(s * vec2(1.0, 0.65), seed);
    float n2 = fbm(s * vec2(1.8, 1.2) - vec2(0.0, t * 1.2), seed + 53.0);
    float vm = smoothstep(0.02, 0.58, 1.0 - abs(rawUv.y - 0.5) * 2.0);
    float core = pow(1.0 - smoothstep(0.02, 0.26, abs(rawUv.y - 0.5)), 1.8);
    return clamp((smoothstep(0.28, 0.86, n1 * 0.68 + n2 * 0.45) * vm + core * 0.55 * n1) * 1.25, 0.0, 1.0);
  } else if (pat == 22) { // crescent anime slash
    float hp = (hasDur > 0.5 ? localU : fract(t * 0.9)) * 1.15;
    float tu = smoothstep(hp - 0.82, hp - 0.08, rawUv.x) * (1.0 - smoothstep(hp - 0.02, hp + 0.08, rawUv.x));
    float at = pow(max(sin(rawUv.x * 3.1415926), 0.0), 0.55);
    float ser = ridged(s * vec2(2.8, 0.85), seed + 13.0);
    float vo = rawUv.y - 0.56;
    float lead = pow(1.0 - smoothstep(0.004, 0.065, abs(vo - 0.22 * at)), 1.5);
    float bw = max(0.34 * at, 0.04);
    float body = (1.0 - smoothstep(bw * 0.2, bw, abs(vo))) * smoothstep(0.22, 0.82, ser);
    return clamp((lead * 1.15 + body * 0.95) * (0.28 + 0.92 * tu), 0.0, 1.0);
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
    float fadeIn = uTimeEnv[i].w;
    float fadeOut = uExtra2[i].x;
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
      float fin = fadeIn > 0.001 ? smoothstep(0.0, fadeIn, localU) : 1.0;
      float fout = fadeOut > 0.001 ? (1.0 - smoothstep(1.0 - fadeOut, 1.0, localU)) : 1.0;
      envA = fin * fout;
    } else if (dur > 0.001) {
      float cyc = max(uStackDur, dur);
      float lt = mod(elapsed, cyc);
      if (lt > dur) continue;
      localU = clamp(lt / dur, 0.0, 1.0);
      float fin = fadeIn > 0.001 ? smoothstep(0.0, fadeIn, localU) : 1.0;
      float fout = fadeOut > 0.001 ? (1.0 - smoothstep(1.0 - fadeOut, 1.0, localU)) : 1.0;
      envA = fin * fout;
    } else {
      localU = mod(elapsed, max(uStackDur, 1.0)) / max(uStackDur, 1.0);
    }

    float rawVal = evalPattern(uPat[i], vUv, uScalePan[i].xy, uScalePan[i].zw, uRpwSeed[i].x, uRpwSeed[i].y, uRpwSeed[i].z, uExtra[i].w, uRpwSeed[i].w, t, localU, hasDur, extWarp);
    float val = clamp((rawVal - 0.5) * uExtra[i].z + 0.5, 0.0, 1.0);
    int bl = uBlend[i];
    if (uExtra[i].y >= 1.5 && bl != 5 && bl != 2 && bl != 4) {
      float stp = uExtra[i].y;
      float x = val * stp;
      val = clamp((floor(x) + smoothstep(0.38, 0.62, fract(x))) / stp, 0.0, 1.0);
    }
    if (bl == 5) { // distort flowmap
      float val2 = evalPattern(uPat[i], vUv + vec2(0.17, 0.29), uScalePan[i].xy, uScalePan[i].zw, uRpwSeed[i].x, uRpwSeed[i].y, uRpwSeed[i].z, 0.0, uRpwSeed[i].w, t, localU, hasDur, vec2(0.0));
      extWarp += (vec2(val, val2) - 0.5) * op * envA * 0.22;
      continue;
    }
    if (bl == 2) { float m = mix(1.0, val * envA, op); accRgb *= m; accA *= m; continue; }
    if (bl == 4) { float sk = clamp(val * op * envA, 0.0, 1.0); accA = max(0.0, accA - sk); accRgb *= (1.0 - sk * 0.85); continue; }

    float erode = uEio[i].x;
    float edgeGlow = uEio[i].y;
    float la = val;
    float eb = 0.0;
    if (erode > 0.001) {
      float th = smoothstep(0.42, 1.0, localU) * erode * 0.78;
      la = smoothstep(th, th + 0.16, val);
      eb = smoothstep(th - 0.03, th + 0.05, val) * (1.0 - smoothstep(th + 0.05, th + 0.18, val)) * edgeGlow;
    }
    la = clamp(la * op * envA, 0.0, 1.0);

    vec3 c1 = pow(max(uC1[i], vec3(0.0)), vec3(2.2));
    vec3 c2 = pow(max(uC2[i], vec3(0.0)), vec3(2.2));
    float heat = clamp(val * 1.18 + eb * 0.45, 0.0, 1.0);
    float mult = uEio[i].z * (1.0 + eb * 2.4);
    vec3 lrgb;
    if (uExtra[i].x > 0.5) { // blackbody
      vec3 c3 = uC3[i].x >= 0.0 ? pow(max(uC3[i], vec3(0.0)), vec3(2.2)) : vec3(1.45, 1.32, 1.05);
      vec3 a = mix(c1 * 0.14, c1, smoothstep(0.08, 0.42, heat));
      vec3 b = mix(a, c2, smoothstep(0.38, 0.74, heat));
      lrgb = mix(b, c3, smoothstep(0.72, 0.98, heat)) * mult;
    } else if (uC3[i].x >= 0.0) {
      vec3 c3 = pow(max(uC3[i], vec3(0.0)), vec3(2.2));
      lrgb = mix(mix(c1 * 0.55, c2, smoothstep(0.12, 0.55, heat)), c3 * 1.35, smoothstep(0.55, 0.96, heat)) * mult;
    } else {
      lrgb = mix(mix(c1 * 0.55, c2, smoothstep(0.18, 0.78, heat)), vec3(1.45, 1.40, 1.35), smoothstep(0.76, 1.0, heat) * 0.65) * mult;
    }

    if (bl == 1) {
      accRgb = mix(accRgb, lrgb, la);
      accA = clamp(accA + la * (1.0 - accA), 0.0, 1.0);
    } else if (bl == 3) {
      vec3 sc = clamp(lrgb * la, 0.0, 1.0);
      accRgb += sc * (1.0 - clamp(accRgb, 0.0, 1.0));
      accA = clamp(accA + la * (1.0 - accA), 0.0, 1.0);
    } else {
      accRgb += lrgb * la;
      accA = clamp(accA + la * 0.85, 0.0, 1.0);
    }
  }

  if (uFresnel > 0.005) {
    vec3 N = normalize(vNorm);
    vec3 V = normalize(uCamPos - vWorldPos);
    float fr = pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 2.4);
    accRgb *= (1.0 + fr * uFresnel * 2.0);
    accA = clamp(accA + fr * uFresnel * 0.22, 0.0, 1.0);
  }
  accA *= uMatOpacity;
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

const shadowVS = `#version 300 es
precision highp float;
layout(location=0) in vec3 aPos;
layout(location=3) in vec4 aJoints;
layout(location=4) in vec4 aWeights;
uniform mat4 uLightVP;
uniform mat4 uModel;
uniform int uSkinned;
uniform mat4 uBoneMats[32];
void main() {
  vec4 wp = uModel * vec4(aPos, 1.0);
  if (uSkinned == 1) {
    mat4 skinM = uBoneMats[int(aJoints.x+0.5)] * aWeights.x + uBoneMats[int(aJoints.y+0.5)] * aWeights.y
               + uBoneMats[int(aJoints.z+0.5)] * aWeights.z + uBoneMats[int(aJoints.w+0.5)] * aWeights.w;
    wp = skinM * wp;
  }
  gl_Position = uLightVP * wp;
}`;
const shadowFS = `#version 300 es
precision highp float;
void main() {}`;

// Real-Time WebGL2 HDR Bloom Post-Process Shaders (Half-Res Separable Gaussian + Screen Composite)
const postVS = `#version 300 es
precision highp float;
out vec2 vUv;
void main() {
  vec2 p = vec2((gl_VertexID == 1) ? 3.0 : -1.0, (gl_VertexID == 2) ? 3.0 : -1.0);
  vUv = p * 0.5 + 0.5;
  gl_Position = vec4(p, 0.0, 1.0);
}`;
const bloomExtractFS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uScene;
out vec4 fragColor;
void main() {
  vec3 c = texture(uScene, vUv).rgb;
  float lum = dot(c, vec3(0.299, 0.587, 0.114));
  float mask = smoothstep(0.68, 0.98, lum);
  fragColor = vec4(c * mask * 1.15, 1.0);
}`;
const bloomBlurFS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uTex;
uniform vec2 uDir;
out vec4 fragColor;
void main() {
  vec3 acc = texture(uTex, vUv).rgb * 0.227027;
  acc += (texture(uTex, vUv + uDir * 1.3846).rgb + texture(uTex, vUv - uDir * 1.3846).rgb) * 0.316216;
  acc += (texture(uTex, vUv + uDir * 3.2307).rgb + texture(uTex, vUv - uDir * 3.2307).rgb) * 0.070270;
  fragColor = vec4(acc, 1.0);
}`;
const bloomCompFS = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uScene;
uniform sampler2D uBloom;
uniform float uBloomStrength;
out vec4 fragColor;
void main() {
  vec3 base = texture(uScene, vUv).rgb;
  vec3 glow = texture(uBloom, vUv).rgb * uBloomStrength;
  // Soft screen-additive bloom preserves highlights without blowing out white
  vec3 col = base + glow * (1.0 - base * 0.35);
  fragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
}`;

const progMesh = makeProgram(meshVS, meshFS);
const progShadow = makeProgram(shadowVS, shadowFS);
const progVfx = makeProgram(meshVS, vfxFS);
const progGrid = makeProgram(gridVS, gridFS);
const progPart = makeProgram(partVS, partFS);
const progBloomExt = makeProgram(postVS, bloomExtractFS);
const progBloomBlur = makeProgram(postVS, bloomBlurFS);
const progBloomComp = makeProgram(postVS, bloomCompFS);
const postEmptyVao = gl.createVertexArray();

const shadowSize = 1024;
const shadowTex = gl.createTexture();
gl.bindTexture(gl.TEXTURE_2D, shadowTex);
gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, shadowSize, shadowSize, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
const shadowFbo = gl.createFramebuffer();
gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFbo);
gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shadowTex, 0);
gl.drawBuffers([gl.NONE]);
gl.readBuffer(gl.NONE);
gl.bindFramebuffer(gl.FRAMEBUFFER, null);

const uShadow = cacheUniforms(progShadow, ["uLightVP", "uModel", "uSkinned", "uBoneMats"]);
const uMesh = cacheUniforms(progMesh, [
  "uVP", "uLightVP", "uModel", "uSkinned", "uBoneMats", "uOutlineWidth", "uCamPos", "uSkyTop", "uSkyBot",
  "uLightCount", "uLightPos", "uLightCol", "uColor", "uEmissive", "uEmissiveInt",
  "uRough", "uMetal", "uOpacity", "uUvScale", "uShadeMode", "uMatShade", "uSelected",
  "uAlbedoMap", "uNormalMap", "uHasTex", "uShadowMap", "uHasShadow",
]);
const uVfx = cacheUniforms(progVfx, [
  "uVP", "uModel", "uSkinned", "uBoneMats", "uCamPos", "uFresnel", "uMatOpacity",
  "uTime", "uStackDur", "uLayerCount", "uPat", "uBlend", "uC1", "uC2", "uC3",
  "uScalePan", "uRpwSeed", "uTimeEnv", "uEio", "uExtra", "uExtra2", "uSelected",
]);
const uGrid = cacheUniforms(progGrid, ["uVP"]);
const uPart = cacheUniforms(progPart, ["uVP", "uProjScale"]);
const uBloomExt = cacheUniforms(progBloomExt, ["uScene"]);
const uBloomBlur = cacheUniforms(progBloomBlur, ["uTex", "uDir"]);
const uBloomComp = cacheUniforms(progBloomComp, ["uScene", "uBloom", "uBloomStrength"]);

// Dynamic VBO uploader: reuses GPU allocation via bufferSubData when capacity suffices
const dynBufCap = new WeakMap();

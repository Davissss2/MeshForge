// MeshForge Studio — WebGL2 Shaders & Uniform Cache
// --- WebGL2 Setup ---
const canvas = $("glCanvas");
const gl = canvas.getContext("webgl2", { antialias: true });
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

const progMesh = makeProgram(meshVS, meshFS);
const progShadow = makeProgram(shadowVS, shadowFS);
const progVfx = makeProgram(meshVS, vfxFS);
const progGrid = makeProgram(gridVS, gridFS);
const progPart = makeProgram(partVS, partFS);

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
  "uVP", "uModel", "uSkinned", "uBoneMats", "uTime", "uStackDur", "uLayerCount",
  "uPat", "uBlend", "uC1", "uC2", "uScalePan", "uRpwSeed", "uTimeEnv", "uEio", "uSelected",
]);
const uGrid = cacheUniforms(progGrid, ["uVP"]);
const uPart = cacheUniforms(progPart, ["uVP", "uProjScale"]);

// Dynamic VBO uploader: reuses GPU allocation via bufferSubData when capacity suffices
const dynBufCap = new WeakMap();

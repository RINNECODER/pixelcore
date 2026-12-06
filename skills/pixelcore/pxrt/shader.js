// pxrt/shader — the GLSL ES 3.00 path: one fragment per output px. A ray from a perspective camera is marched through
// signed distance fields of the scene's primitives (looked up through an XZ grid), shaded by every light sample that
// the scene's EMISSIVE geometry produced (soft shadows by marching toward each), with ambient from the sky and its
// occlusion, one mirror bounce on reflective materials, and depth fog. The lit linear colour is then snapped to the
// hit material's palette row (its ramp and the ramp tinted by each light family), dithered only at a band's edge.
// Nothing here knows a subject: every value comes from the packed scene (pack.js).

export const VERT = `#version 300 es
in vec2 aPos; void main() { gl_Position = vec4(aPos, 0.0, 1.0); }`;

export const FRAG = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D;
uniform sampler2D uPrims, uMats, uLights, uGrid, uList, uPoly, uPal;
uniform vec2 uRes; uniform float uTime;
uniform vec3 uCamPos, uCamF, uCamR, uCamU; uniform float uTanHalf;
uniform int uNumLights, uPalW;
uniform vec3 uGridMin, uGridMax; uniform ivec2 uGridN;
uniform vec3 uSkyTop, uSkyHor, uSkyAmb, uGroundAmb, uFog; uniform float uFogDensity, uFogStart, uAmbient;
uniform float uCloud, uScatter, uExposure; uniform vec3 uCloudLit, uCloudDark;
uniform int uSkyRow, uDebug, uMaxSteps; uniform float uFar, uDither, uOutline;
out vec4 outColor;

const int MAXCELL = 48;
vec4 tex(sampler2D s, int i) { int w = textureSize(s, 0).x; return texelFetch(s, ivec2(i % w, i / w), 0); }
uint hashu(uint x) { x ^= x >> 16; x *= 0x7feb352du; x ^= x >> 15; x *= 0x846ca68bu; x ^= x >> 16; return x; }
float hash3(ivec3 c, uint s) { return float(hashu(uint(c.x) * 73856093u ^ uint(c.y) * 19349663u ^ uint(c.z) * 83492791u ^ s * 2654435761u)) / 4294967295.0; }
vec3 qrot(vec4 q, vec3 v) { vec3 t = 2.0 * cross(q.xyz, v); return v + q.w * t + cross(q.xyz, t); }
vec3 qinv(vec4 q, vec3 v) { return qrot(vec4(-q.xyz, q.w), v); }

// ---- primitives (local space)
float sdBox(vec3 p, vec3 b, float r) { vec3 q = abs(p) - b + r; return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0) - r; }
float sdCylY(vec3 p, float r, float h, float rr) { vec2 d = vec2(length(p.xz), abs(p.y)) - vec2(r - rr, h - rr); return min(max(d.x, d.y), 0.0) + length(max(d, 0.0)) - rr; }
float sdCapX(vec3 p, float hl, float r) { p.x -= clamp(p.x, -hl, hl); return length(p) - r; }
float sdPoly2(vec2 p, int off, int n) {
  vec2 v0 = tex(uPoly, off).xy; float d = dot(p - v0, p - v0); float s = 1.0;
  for (int i = 0, j = n - 1; i < 64; j = i, i++) {
    if (i >= n) break;
    vec2 vi = tex(uPoly, off + i).xy, vj = tex(uPoly, off + j).xy, e = vj - vi, w = p - vi;
    vec2 b = w - e * clamp(dot(w, e) / dot(e, e), 0.0, 1.0); d = min(d, dot(b, b));
    bvec3 c = bvec3(p.y >= vi.y, p.y < vj.y, e.x * w.y > e.y * w.x);
    if (all(c) || all(not(c))) s *= -1.0;
  }
  return s * sqrt(d);
}
float sdPrism(vec3 p, int off, int n, float hd, float r) { float d2 = sdPoly2(p.xy, off, n); vec2 w = vec2(d2 + r, abs(p.z) - hd + r); return min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - r; }
float sdTorusZ(vec3 p, float R, float r) { vec2 q = vec2(length(p.xy) - R, p.z); return length(q) - r; }
float sdGear(vec3 p, float R, float hd, float teeth, float tooth) {   // a toothed disc in local xy, extruded along z
  float a = atan(p.y, p.x), rr = length(p.xy), k = 6.28318 / teeth;
  float f = abs(mod(a + k * 0.5, k) - k * 0.5) / k;          // 0 at a tooth centre
  float rad = R + tooth * (f < 0.22 ? 1.0 : f < 0.32 ? (0.32 - f) / 0.1 : 0.0);
  vec2 w = vec2(rr - rad, abs(p.z) - hd); return min(max(w.x, w.y), 0.0) + length(max(w, 0.0));
}

float primDist(int i, vec3 p) {
  vec4 h = tex(uPrims, i * 5), pos = tex(uPrims, i * 5 + 1), q = tex(uPrims, i * 5 + 2), a = tex(uPrims, i * 5 + 3), b = tex(uPrims, i * 5 + 4);
  vec3 l = qinv(q, p - pos.xyz);
  int t = int(h.x);
  if (t == 1) return sdBox(l, a.xyz, a.w);
  if (t == 2) return sdCylY(l, a.x, a.y, a.z);
  if (t == 3) return length(l) - a.x;
  if (t == 4) return sdCapX(l, a.x, a.y);
  if (t == 5) return sdPrism(l, int(b.x), int(b.y), a.x, a.y);
  if (t == 6) return sdTorusZ(l, a.x, a.y);
  if (t == 7) return sdGear(l, a.x, a.y, a.z, a.w);
  return 1e9;
}

ivec2 cellOf(vec3 p) { vec2 u = (p.xz - uGridMin.xz) / (uGridMax.xz - uGridMin.xz); return clamp(ivec2(floor(u * vec2(uGridN))), ivec2(0), uGridN - 1); }
bool inGrid(vec3 p) { return all(greaterThanEqual(p.xz, uGridMin.xz)) && all(lessThan(p.xz, uGridMax.xz)); }

// distance to the nearest primitive listed in p's cell; id = its index
float map(vec3 p, out int id) {
  id = -1; float d = 1e9;
  if (!inGrid(p)) return d;
  ivec2 c = cellOf(p); vec4 cell = tex(uGrid, c.y * uGridN.x + c.x);
  int start = int(cell.x), n = int(cell.y);
  for (int k = 0; k < MAXCELL; k++) {
    if (k >= n) break;
    int i = int(tex(uList, start + k).x);
    float di = primDist(i, p);
    if (di < d) { d = di; id = i; }
  }
  return d;
}
float mapD(vec3 p) { int id; return map(p, id); }
// the same, ignoring one primitive (a light's own emitter never shadows it)
float mapSkip(vec3 p, int skip) {
  if (!inGrid(p)) return 1e9;
  ivec2 c = cellOf(p); vec4 cell = tex(uGrid, c.y * uGridN.x + c.x);
  int start = int(cell.x), n = int(cell.y); float d = 1e9;
  for (int k = 0; k < MAXCELL; k++) { if (k >= n) break; int i = int(tex(uList, start + k).x); if (i != skip) d = min(d, primDist(i, p)); }
  return d;
}
// how far a ray may step before it leaves p's grid cell (so a primitive listed in the next cell is never skipped)
float cellExit(vec3 p, vec3 rd) {
  vec2 sz = (uGridMax.xz - uGridMin.xz) / vec2(uGridN), c = vec2(cellOf(p)), lo = uGridMin.xz + c * sz, hi = lo + sz;
  vec2 d = rd.xz, t = vec2(1e9);
  if (abs(d.x) > 1e-6) t.x = ((d.x > 0.0 ? hi.x : lo.x) - p.x) / d.x;
  if (abs(d.y) > 1e-6) t.y = ((d.y > 0.0 ? hi.y : lo.y) - p.z) / d.y;
  return max(min(t.x, t.y), 0.0) + 1e-3;
}
// first hit along a ray; returns t (or -1) and the primitive index
float march(vec3 ro, vec3 rd, float tmax, out int id) {
  float t = 0.0; id = -1;
  // enter the grid box first
  vec3 inv = 1.0 / rd, t0 = (uGridMin - ro) * inv, t1 = (uGridMax - ro) * inv, tn = min(t0, t1), tf = max(t0, t1);
  float enter = max(max(tn.x, tn.z), 0.0), leave = min(tf.x, tf.z);
  if (leave < enter) return -1.0;
  t = enter;
  for (int s = 0; s < 400; s++) {
    if (s >= uMaxSteps || t > min(tmax, leave)) break;
    vec3 p = ro + rd * t; int pid;
    if ((p.y > uGridMax.y && rd.y >= 0.0) || (p.y < uGridMin.y && rd.y <= 0.0)) break;
    float d = map(p, pid);
    float eps = 0.0007 * t + 0.002;
    if (d < eps) { id = pid; return t; }
    t += min(d, cellExit(p, rd));
  }
  return -1.0;
}
vec3 normalAt(vec3 p, float t) {
  float e = 0.0006 * t + 0.001; vec2 k = vec2(1, -1);
  return normalize(k.xyy * mapD(p + k.xyy * e) + k.yyx * mapD(p + k.yyx * e) + k.yxy * mapD(p + k.yxy * e) + k.xxx * mapD(p + k.xxx * e));
}
float softShadow(vec3 ro, vec3 rd, float tmax, float k, int skip) {
  float res = 1.0, t = 0.02;
  for (int s = 0; s < 64; s++) {
    if (t >= tmax) break;
    vec3 p = ro + rd * t;
    if (!inGrid(p)) { t += 0.5; if (t > tmax) break; continue; }
    float h = mapSkip(p, skip);
    if (h < 0.001) return 0.0;
    res = min(res, k * h / t);
    t += clamp(min(h, cellExit(p, rd)), 0.01, 4.0);
  }
  return clamp(res, 0.0, 1.0);
}
float ambientOcc(vec3 p, vec3 n) {
  float o = 0.0, w = 1.0;
  for (int i = 1; i <= 5; i++) { float h = 0.06 * float(i); o += w * (h - mapD(p + n * h)); w *= 0.6; }
  return clamp(1.0 - 2.2 * o, 0.0, 1.0);
}

// ---- materials: m*4 texels: [row, rampN, pattern, seed] [emit.rgb, emitPow] [spec, rough, refl, outline] [pa, pb, pc, pd]
struct Mat { int row, n, pat; float seed; vec3 emit; float epow, spec, rough, refl, outline; vec4 pp; };
Mat matOf(int m) {
  vec4 a = tex(uMats, m * 4), b = tex(uMats, m * 4 + 1), c = tex(uMats, m * 4 + 2), d = tex(uMats, m * 4 + 3);
  return Mat(int(a.x), int(a.y), int(a.z), a.w, b.rgb, b.a, c.x, c.y, c.z, c.w, d);
}
vec3 srgb2lin(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(0.04045, c)); }
vec3 palCol(int row, int k) { return texelFetch(uPal, ivec2(k, row), 0).rgb; }
// Patterns pick a ramp step (albedo is material, never light) and may make a cell emit.
// 0 plain · 1 windows (cell x,y in metres; lit share; blink rate) · 2 courses · 3 panels · 4 grime · 5 stripes
struct Surf { float step; vec3 emit; float emitK; float spec; };
Surf pattern(Mat M, vec3 lp, vec3 ln, int pid) {
  Surf s = Surf(0.5, vec3(0), 0.0, M.spec);
  vec2 uv = abs(ln.z) > 0.5 ? lp.xy : abs(ln.x) > 0.5 ? lp.zy : lp.xz;
  uint sd = uint(M.seed) + uint(pid) * 7919u;   // each primitive its own layout
  if (M.pat == 1) {
    vec2 cell = M.pp.xy, f = fract(uv / cell), id = floor(uv / cell);
    bool win = f.x > 0.18 && f.x < 0.82 && f.y > 0.22 && f.y < 0.8 && abs(ln.y) < 0.5;
    float h = hash3(ivec3(int(id.x), int(id.y), int(dot(ln, vec3(1, 2, 3)))), sd);
    float blink = M.pp.w > 0.0 ? hash3(ivec3(int(id.x), int(id.y), int(floor(uTime * M.pp.w))), sd + 7u) : 1.0;
    if (win) {
      s.step = 0.12; s.spec = 0.5;
      if (h < M.pp.z && (blink > 0.25 || h < M.pp.z * 0.5)) { s.emitK = 0.55 + 0.45 * hash3(ivec3(int(id.x), int(id.y), 3), sd + 3u); s.emit = M.emit; }
    } else s.step = f.y < 0.12 ? 0.75 : 0.5;
  } else if (M.pat == 2) {
    vec2 cell = M.pp.xy; float row = floor(uv.y / cell.y); vec2 f = fract(vec2(uv.x / cell.x + 0.5 * mod(row, 2.0), uv.y / cell.y));
    s.step = (f.x < 0.06 || f.y < 0.12) ? 0.25 : 0.45 + 0.15 * hash3(ivec3(int(floor(uv.x / cell.x + 0.5 * mod(row, 2.0))), int(row), 0), sd);
  } else if (M.pat == 3) {
    vec2 f = fract(uv / M.pp.xy); s.step = (f.x < 0.04 || f.y < 0.04) ? 0.3 : 0.55;
  } else if (M.pat == 4) {
    vec2 c = floor(uv / M.pp.x); float n = hash3(ivec3(int(c.x), int(c.y), 0), sd) * 0.5 + hash3(ivec3(int(c.x / 3.0), int(c.y / 3.0), 1), sd) * 0.5;
    s.step = 0.5 + (n - 0.5) * M.pp.y;
  } else if (M.pat == 5) {
    s.step = fract((uv.x + uv.y) / M.pp.x) < 0.5 ? 0.25 : 0.7;
  }
  return s;
}

// the light samples: l*2 texels [pos.xyz, size] [rgb*power, reach]
vec3 lightAt(vec3 p, vec3 n, vec3 rd, float spec, float rough, bool shadows) {
  vec3 acc = vec3(0);
  for (int i = 0; i < 256; i++) {
    if (i >= uNumLights) break;
    vec4 a = tex(uLights, i * 3), b = tex(uLights, i * 3 + 1);
    vec3 L = a.xyz - p; float d2 = dot(L, L), reach = b.w;
    if (d2 > reach * reach) continue;
    float d = sqrt(d2); L /= d;
    float ndl = dot(n, L);
    if (ndl <= 0.0) continue;
    float fall = 1.0 / (d2 + a.w * a.w) * smoothstep(reach, reach * 0.6, d);
    vec3 hv = normalize(L - rd); float sp = spec * pow(max(dot(n, hv), 0.0), mix(64.0, 8.0, rough));
    vec3 c = b.rgb * fall * (ndl + sp);
    // a faint contribution skips its shadow ray (it cannot change the snapped colour)
    if (shadows && max(c.r, max(c.g, c.b)) > 0.003) c *= softShadow(p + n * 0.02, L, d - a.w, 10.0, int(tex(uLights, i * 3 + 2).x));
    acc += c;
  }
  return acc;
}
vec3 sky(vec3 rd) {
  float h = clamp(rd.y * 2.2 + 0.15, 0.0, 1.0);
  vec3 c = mix(uSkyHor, uSkyTop, h);
  if (uCloud > 0.0 && rd.y > -0.02) {   // a cloud deck: value noise on a plane above, lit from below by the horizon
    vec2 uv = rd.xz / max(rd.y + 0.12, 0.05) * 1.6;
    float n = 0.0, a = 0.5; vec2 q = uv;
    for (int o = 0; o < 4; o++) { vec2 i = floor(q), f = fract(q); f = f * f * (3.0 - 2.0 * f);
      float v = mix(mix(hash3(ivec3(i, 0), 9u), hash3(ivec3(i + vec2(1, 0), 0), 9u), f.x), mix(hash3(ivec3(i + vec2(0, 1), 0), 9u), hash3(ivec3(i + vec2(1, 1), 0), 9u), f.x), f.y);
      n += a * v; a *= 0.5; q *= 2.03; }
    float m = smoothstep(0.55 - uCloud * 0.25, 0.75, n) * smoothstep(-0.02, 0.15, rd.y);
    c = mix(c, mix(uCloudLit, uCloudDark, smoothstep(0.0, 0.5, rd.y)), m);
  }
  return c;
}
// light scattered toward the eye by the air between the camera and t: the glow around every emitter, unshadowed
vec3 inscatter(vec3 ro, vec3 rd, float tmax) {
  if (uScatter <= 0.0) return vec3(0);
  vec3 acc = vec3(0);
  for (int i = 0; i < 256; i++) {
    if (i >= uNumLights) break;
    vec4 a = tex(uLights, i * 3), b = tex(uLights, i * 3 + 1);
    vec3 q = a.xyz - ro; float s = dot(q, rd), h2 = dot(q, q) - s * s;
    if (h2 > b.w * b.w) continue;
    float h = sqrt(max(h2, 0.0)) + a.w * 0.5 + 0.05;
    acc += b.rgb * (atan((tmax - s) / h) + atan(s / h)) / h * smoothstep(b.w * 0.35, 0.0, h);   // the glow hugs its source
  }
  return acc * uScatter;
}
// OKLab distance for the snap
vec3 oklab(vec3 c) {
  vec3 lms = mat3(0.4122214708, 0.2119034982, 0.0883024619, 0.5363325363, 0.6806995451, 0.2817188376, 0.0514459929, 0.1073969566, 0.6299787005) * c;
  lms = pow(max(lms, 0.0), vec3(1.0 / 3.0));
  return mat3(0.2104542553, 1.9779984951, 0.0259040371, 0.7936177850, -2.4285922050, 0.7827717662, -0.0040720468, 0.4505937099, -0.8086757660) * lms;
}
float bayer(ivec2 p) { int m[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5); return (float(m[(p.y & 3) * 4 + (p.x & 3)]) + 0.5) / 16.0; }
vec3 snapRow(vec3 lin, int row, ivec2 px) {
  vec3 o = oklab(lin); float d1 = 1e9, d2 = 1e9; vec3 c1 = vec3(0), c2 = vec3(0);
  for (int k = 0; k < 64; k++) {
    if (k >= uPalW) break;
    vec4 pc = texelFetch(uPal, ivec2(k, row), 0);
    if (pc.a < 0.5) continue;
    float d = distance(o, oklab(srgb2lin(pc.rgb)));
    if (d < d1) { d2 = d1; c2 = c1; d1 = d; c1 = pc.rgb; } else if (d < d2) { d2 = d; c2 = pc.rgb; }
  }
  float r = d1 / (d1 + d2 + 1e-6);   // 0 = on c1, 0.5 = halfway to c2
  return (uDither > 0.0 && r > 0.5 - uDither && bayer(px) < (r - (0.5 - uDither)) / uDither * 0.5) ? c2 : c1;
}

void main() {
  ivec2 px = ivec2(gl_FragCoord.xy);
  vec2 ndc = (gl_FragCoord.xy / uRes) * 2.0 - 1.0;
  vec3 rd = normalize(uCamF + ndc.x * uTanHalf * (uRes.x / uRes.y) * uCamR + ndc.y * uTanHalf * uCamU), ro = uCamPos;
  int id; float t = march(ro, rd, uFar, id);
  if (t < 0.0) {   // the sky: its own row
    outColor = vec4(snapRow(sky(rd) + inscatter(ro, rd, uFar), uSkyRow, px), 1.0); return;
  }
  vec3 p = ro + rd * t, n = normalAt(p, t);
  vec4 h = tex(uPrims, id * 5), ppos = tex(uPrims, id * 5 + 1), pq = tex(uPrims, id * 5 + 2);
  Mat M = matOf(int(h.y));
  vec3 lp = qinv(pq, p - ppos.xyz), ln = qinv(pq, n);
  Surf S = pattern(M, lp, ln, id);
  // albedo: the ramp step the pattern chose (rows hold the ramp first, its tints after)
  int k = clamp(int(S.step * float(M.n - 1) + 0.5), 0, M.n - 1);
  vec3 alb = srgb2lin(palCol(M.row, k));
  vec3 col;
  bool glowing = M.epow > 0.0 || S.emitK > 0.0;
  if (glowing) {
    vec3 e = M.epow > 0.0 ? M.emit : S.emit * S.emitK;
    col = e * (M.epow > 0.0 ? 1.0 : 1.0);
  } else {
    float ao = ambientOcc(p, n);
    vec3 amb = mix(uGroundAmb, uSkyAmb, n.y * 0.5 + 0.5) * ao * uAmbient;
    col = alb * (amb + lightAt(p, n, rd, S.spec, M.rough, true)) * uExposure;
    if (M.refl > 0.0) {   // one mirror bounce: what the ray meets, lit without shadows
      vec3 rr = reflect(rd, n); int rid; float rt = march(p + n * 0.03, rr, uFar * 0.6, rid);
      vec3 rc;
      if (rt < 0.0) rc = sky(rr);
      else {
        vec3 q = p + n * 0.03 + rr * rt, qn = normalAt(q, rt); vec4 qh = tex(uPrims, rid * 5), qpos = tex(uPrims, rid * 5 + 1), qq = tex(uPrims, rid * 5 + 2);
        Mat R = matOf(int(qh.y)); Surf RS = pattern(R, qinv(qq, q - qpos.xyz), qinv(qq, qn), rid);
        vec3 ra = srgb2lin(palCol(R.row, clamp(int(RS.step * float(R.n - 1) + 0.5), 0, R.n - 1)));
        rc = (R.epow > 0.0) ? R.emit : (RS.emitK > 0.0 ? RS.emit * RS.emitK : ra * (uSkyAmb * uAmbient + lightAt(q, qn, rr, 0.0, 1.0, false)));
        rc = mix(rc, uFog, 1.0 - exp(-max(rt - uFogStart, 0.0) * uFogDensity));
      }
      float fres = M.refl * (0.35 + 0.65 * pow(1.0 - max(dot(-rd, n), 0.0), 3.0));
      col = mix(col, rc, fres);
    }
  }
  col = mix(col, uFog, 1.0 - exp(-max(t - uFogStart, 0.0) * uFogDensity)) + inscatter(ro, rd, t);
  if (uDebug == 5) { outColor = vec4(pow(glowing ? vec3(1) : lightAt(p, n, rd, 0.0, 1.0, true) + mix(uGroundAmb, uSkyAmb, n.y * 0.5 + 0.5) * uAmbient, vec3(1.0 / 2.2)), 1); return; }
  if (uDebug == 1) { outColor = vec4(n * 0.5 + 0.5, 1); return; }
  if (uDebug == 2) { outColor = vec4(vec3(exp(-t / 25.0)), 1); return; }
  if (uDebug == 3) { outColor = vec4(pow(col, vec3(1.0 / 2.2)), 1); return; }
  vec3 o = snapRow(col, glowing ? int(h.z) : M.row, px);
  // selective outline: where a near surface meets something much farther, one step darker on the near side
  if (M.outline > 0.0 && !glowing) {
    int id2; float t2 = march(ro, normalize(uCamF + (ndc.x + 2.0 / uRes.x) * uTanHalf * (uRes.x / uRes.y) * uCamR + ndc.y * uTanHalf * uCamU), uFar, id2);
    int id3; float t3 = march(ro, normalize(uCamF + ndc.x * uTanHalf * (uRes.x / uRes.y) * uCamR + (ndc.y + 2.0 / uRes.y) * uTanHalf * uCamU), uFar, id3);
    if ((t2 < 0.0 || t2 > t * (1.0 + M.outline)) || (t3 < 0.0 || t3 > t * (1.0 + M.outline))) o = snapRow(srgb2lin(o) * 0.55, M.row, px);
  }
  outColor = vec4(o, 1.0);
}`;

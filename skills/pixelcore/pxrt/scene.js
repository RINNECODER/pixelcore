// pxrt/scene — the scene builder and packer. Runs in the browser (render) and in Node (checks).
//
// A scene module default-exports `build(S)`, called once per frame with S.t (seconds, already wrapped into the loop)
// and S.f (frame index). It declares, never paints:
//   S.frame({ w, h, fps, seconds })                     output size in art px and the loop
//   S.camera({ pos, look, fov })                         a perspective camera (metres, degrees)
//   S.air({ exposure, top, horizon, skyAmbient, groundAmbient, ambient, fog, fogDensity, fogStart, scatter, cloud, cloudLit, cloudDark })
//   S.material(name, { ramp, pattern, spec, rough, refl, outline })            a surface: albedo ramp dark → light
//   S.material(name, { emit, power, ... })                                       a glowing surface: it IS a light
//   S.material(name, { ramp, pattern: { kind: 'windows', cell, lit, blink }, emit, power })  lit cells are lights too
//   S.box(m, { at, size, rot, round })  S.cyl(m, { at, r, h, rot, round })  S.sphere(m, { at, r })
//   S.capsule(m, { from, to, r })  S.prism(m, { at, pts, depth, rot, round })  S.torus(m, { at, R, r, rot })
//   S.gear(m, { at, R, depth, teeth, tooth, rot })      S.group({ at, rot }, () => { ... })
//   every primitive takes { floats: 'why' } when it is meant to hang in the air (a flying car, a hologram),
//   { respawns: 'why' } when it is a particle that starts over (rain, steam), { anchor: 'why' } when it is fixed to something off frame
// There is no addLight, no painted shade and no colour on a primitive: light comes only from emissive geometry and the
// sky, shade only from the trace, colour only from a material's ramp. Sizes are metres; rotations degrees (XYZ order).

export const PRIM = { box: 1, cyl: 2, sphere: 3, capsule: 4, prism: 5, torus: 6, gear: 7 };
export const PATTERN = { plain: 0, windows: 1, courses: 2, panels: 3, grime: 4, stripes: 5 };
const TEX_W = 1024, PAL_W = 64;

// ---------------------------------------------------------------- maths
export const hex = (/** @type {string} */ s) => { const h = s.replace('#', ''); return [0, 2, 4].map((k) => parseInt(h.slice(k, k + 2), 16) / 255); };
export const lin = (/** @type {number} */ c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
export const srgb = (/** @type {number} */ c) => { c = Math.max(0, Math.min(1, c)); return c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055; };
const linHex = (/** @type {string} */ s) => hex(s).map(lin);
const D2R = Math.PI / 180;
/** @returns {number[]} quaternion [x,y,z,w] for euler degrees, applied X then Y then Z */
export function quat(/** @type {number[]} */ [rx = 0, ry = 0, rz = 0] = []) {
  const [cx, sx, cy, sy, cz, sz] = [Math.cos(rx * D2R / 2), Math.sin(rx * D2R / 2), Math.cos(ry * D2R / 2), Math.sin(ry * D2R / 2), Math.cos(rz * D2R / 2), Math.sin(rz * D2R / 2)];
  return qmul(qmul([0, 0, sz, cz], [0, sy, 0, cy]), [sx, 0, 0, cx]);
}
export function qmul(/** @type {number[]} */ a, /** @type {number[]} */ b) {
  return [a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0], a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]];
}
export function qrot(/** @type {number[]} */ q, /** @type {number[]} */ v) {
  const [x, y, z, w] = q, tx = 2 * (y * v[2] - z * v[1]), ty = 2 * (z * v[0] - x * v[2]), tz = 2 * (x * v[1] - y * v[0]);
  return [v[0] + w * tx + (y * tz - z * ty), v[1] + w * ty + (z * tx - x * tz), v[2] + w * tz + (x * ty - y * tx)];
}
const qinv = (/** @type {number[]} */ q, /** @type {number[]} */ v) => qrot([-q[0], -q[1], -q[2], q[3]], v);
const add = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a.map((v, i) => v + b[i]);
const sub = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a.map((v, i) => v - b[i]);
const len = (/** @type {number[]} */ a) => Math.hypot(...a);

// ---------------------------------------------------------------- signed distances (the same as the shader; used by checks)
export function primDist(/** @type {any} */ p, /** @type {number[]} */ w) {
  const l = qinv(p.q, sub(w, p.pos)), a = p.a;
  if (p.type === PRIM.box) { const q = l.map((v, i) => Math.abs(v) - a[i] + a[3]); return len(q.map((v) => Math.max(v, 0))) + Math.min(Math.max(...q), 0) - a[3]; }
  if (p.type === PRIM.cyl) { const dx = Math.hypot(l[0], l[2]) - (a[0] - a[2]), dy = Math.abs(l[1]) - (a[1] - a[2]); return Math.min(Math.max(dx, dy), 0) + Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) - a[2]; }
  if (p.type === PRIM.sphere) return len(l) - a[0];
  if (p.type === PRIM.capsule) return Math.hypot(l[0] - Math.max(-a[0], Math.min(a[0], l[0])), l[1], l[2]) - a[1];
  if (p.type === PRIM.torus) return Math.hypot(Math.hypot(l[0], l[1]) - a[0], l[2]) - a[1];
  // prism and gear: their bounding slab (checks only need "is it near")
  const r = p.type === PRIM.gear ? a[0] + a[3] : p.polyR, hd = p.type === PRIM.gear ? a[1] : a[0];
  return Math.max(Math.hypot(l[0], l[1]) - r, Math.abs(l[2]) - hd);
}

// ---------------------------------------------------------------- the builder
export function createScene(/** @type {number} */ t, /** @type {number} */ f) {
  const S = /** @type {any} */ ({ t, f, out: { w: 320, h: 180, fps: 30, seconds: 4 }, cam: { pos: [0, 1.6, -5], look: [0, 1.6, 0], fov: 55 },
    env: { top: '#0a0614', horizon: '#3a1550', skyAmbient: '#2a2448', groundAmbient: '#141020', ambient: 1, fog: '#2a1640', fogDensity: 0.01, fogStart: 10, scatter: 0.02, cloud: 0, cloudLit: '#55204f', cloudDark: '#1c0f30' },
    mats: [], matByName: new Map(), prims: [], polys: [] });
  const stack = [{ pos: [0, 0, 0], q: [0, 0, 0, 1] }];
  const top = () => stack[stack.length - 1];
  const place = (/** @type {number[]} */ at = [0, 0, 0], /** @type {number[]} */ rot, /** @type {number[] | undefined} */ q0) => { const T = top(); return { pos: add(T.pos, qrot(T.q, at)), q: qmul(T.q, q0 ?? quat(rot)) }; };
  S.frame = (/** @type {any} */ o) => Object.assign(S.out, o);
  S.camera = (/** @type {any} */ o) => Object.assign(S.cam, o);
  S.air = (/** @type {any} */ o) => Object.assign(S.env, o);
  S.material = (/** @type {string} */ name, /** @type {any} */ o = {}) => {
    if (S.matByName.has(name)) return S.matByName.get(name);
    const pat = o.pattern ?? { kind: 'plain' };
    const m = { name, index: S.mats.length, ramp: o.ramp ?? null, emit: o.emit ?? (pat.emit ?? null), power: o.power ?? pat.power ?? 0, glows: !!(o.emit && !o.ramp),
      pattern: pat, spec: o.spec ?? 0.15, rough: o.rough ?? 0.7, refl: o.refl ?? 0, outline: o.outline ?? 0, used: 0 };
    if (!m.glows && !(m.ramp?.length >= 2)) throw new Error(`material "${name}": give a ramp of 2+ colours (dark → light), or emit + power for a glowing one`);
    if (m.glows && !(m.power > 0)) throw new Error(`material "${name}": a glowing material needs power > 0 (it lights the scene)`);
    if (pat.kind === 'windows' && !(pat.emit && m.power > 0)) throw new Error(`material "${name}": windows need emit and power (lit cells are lights)`);
    S.mats.push(m); S.matByName.set(name, m);
    return m;
  };
  const prim = (/** @type {number} */ type, /** @type {any} */ m, /** @type {any} */ o, /** @type {number[]} */ a, /** @type {number} */ bound, extra = {}) => {
    if (!m || m.index === undefined) throw new Error('a primitive needs a material from S.material()');
    for (const k of ["at", "size", "r", "h", "R", "depth", "from", "to"]) if (o[k] !== undefined && [o[k]].flat().some((v) => !Number.isFinite(v))) throw new Error(`a primitive of "${m.name}": ${k} is not a finite number (${JSON.stringify(o[k])})`);
    const { pos, q } = place(o.at, o.rot, o.quat);
    m.used++;
    const p = { type, mat: m, pos, q, a, bound, floats: o.floats ?? null, respawns: o.respawns ?? null, anchor: o.anchor ?? null, id: S.prims.length, ...extra };
    S.prims.push(p);
    return p;
  };
  S.box = (/** @type {any} */ m, /** @type {any} */ o) => { const [w, h, d] = o.size, r = o.round ?? 0; return prim(PRIM.box, m, o, [w / 2, h / 2, d / 2, Math.min(r, w / 2, h / 2, d / 2)], Math.hypot(w, h, d) / 2); };
  S.cyl = (/** @type {any} */ m, /** @type {any} */ o) => prim(PRIM.cyl, m, o, [o.r, o.h / 2, Math.min(o.round ?? 0, o.r, o.h / 2), 0], Math.hypot(o.r, o.h / 2));
  S.sphere = (/** @type {any} */ m, /** @type {any} */ o) => prim(PRIM.sphere, m, o, [o.r, 0, 0, 0], o.r);
  S.capsule = (/** @type {any} */ m, /** @type {any} */ o) => {
    const d = sub(o.to, o.from), L = len(d), mid = o.from.map((/** @type {number} */ v, /** @type {number} */ i) => v + d[i] / 2);
    
    const u = d.map((v) => v / (L || 1)), w = 1 + u[0], qd = w < 1e-6 ? [0, 0, 1, 0] : (() => { const v = [0, -u[2], u[1], w], n = Math.hypot(...v); return v.map((x) => x / n); })();   // turns local +x onto the axis
    return prim(PRIM.capsule, m, { ...o, at: mid, quat: qd }, [L / 2, o.r, 0, 0], L / 2 + o.r);
  };
  S.prism = (/** @type {any} */ m, /** @type {any} */ o) => {
    const off = S.polys.length, n = o.pts.length;
    if (n < 3 || n > 64) throw new Error('prism: 3 to 64 points');
    S.polys.push(...o.pts);
    const polyR = Math.max(...o.pts.map((/** @type {number[]} */ p) => Math.hypot(p[0], p[1])));
    return prim(PRIM.prism, m, o, [o.depth / 2, o.round ?? 0, 0, 0], Math.hypot(polyR, o.depth / 2), { polyOff: off, polyN: n, polyR });
  };
  S.torus = (/** @type {any} */ m, /** @type {any} */ o) => prim(PRIM.torus, m, o, [o.R, o.r, 0, 0], o.R + o.r);
  S.gear = (/** @type {any} */ m, /** @type {any} */ o) => prim(PRIM.gear, m, o, [o.R, o.depth / 2, o.teeth, o.tooth ?? o.R * 0.12], Math.hypot(o.R + (o.tooth ?? o.R * 0.12), o.depth / 2));
  S.group = (/** @type {any} */ o, /** @type {() => void} */ fn) => { stack.push(place(o.at, o.rot)); try { fn(); } finally { stack.pop(); } };
  /** loop helpers: periods must divide the loop, so motion closes */
  S.phase = (/** @type {number} */ cycles = 1) => {
    if (Math.abs(cycles - Math.round(cycles)) > 1e-9) throw new Error(`S.phase(${cycles}): a mover must make a whole number of cycles per loop`);
    return ((t / S.out.seconds) * cycles) % 1;
  };
  return S;
}

// ---------------------------------------------------------------- light samples from emissive geometry
function boxSamples(/** @type {any} */ p, /** @type {number} */ step) {
  const [hx, hy, hz] = p.a, dims = [hx, hy, hz], thin = dims.indexOf(Math.min(...dims)), [u, v] = [0, 1, 2].filter((k) => k !== thin);
  const nu = Math.max(1, Math.round((2 * dims[u]) / step)), nv = Math.max(1, Math.round((2 * dims[v]) / step)), out = [];
  for (let i = 0; i < nu; i++) for (let j = 0; j < nv; j++) {
    const l = [0, 0, 0]; l[u] = -dims[u] + (2 * dims[u] * (i + 0.5)) / nu; l[v] = -dims[v] + (2 * dims[v] * (j + 0.5)) / nv;
    out.push({ pos: add(p.pos, qrot(p.q, l)), size: Math.max(dims[thin] + 0.03, Math.min(dims[u] / nu, dims[v] / nv)), area: (4 * dims[u] * dims[v]) / (nu * nv) });
  }
  return out;
}
function emitterSamples(/** @type {any} */ p, /** @type {number} */ step) {
  const a = p.a;
  if (p.type === PRIM.box) return boxSamples(p, step);
  if (p.type === PRIM.capsule) {
    const n = Math.max(1, Math.round((2 * a[0]) / step)), out = [];
    for (let i = 0; i < n; i++) out.push({ pos: add(p.pos, qrot(p.q, [-a[0] + (2 * a[0] * (i + 0.5)) / n, 0, 0])), size: Math.max(a[1] + 0.03, a[0] / n), area: (2 * a[0] / n) * a[1] * 6.28 });
    return out;
  }
  if (p.type === PRIM.torus) {
    const n = Math.max(4, Math.round((6.28 * a[0]) / step)), out = [];
    for (let i = 0; i < n; i++) { const ang = (6.28 * i) / n; out.push({ pos: add(p.pos, qrot(p.q, [Math.cos(ang) * a[0], Math.sin(ang) * a[0], 0])), size: a[1] + 0.03, area: (6.28 * a[0] / n) * a[1] * 6.28 }); }
    return out;
  }
  return [{ pos: p.pos, size: p.bound + 0.03, area: Math.PI * p.bound * p.bound }];
}
/** window facades: a few samples just outside each big face, power ∝ lit share × area */
function windowSamples(/** @type {any} */ p, /** @type {number} */ step) {
  if (p.type !== PRIM.box) return [];
  const out = [], [hx, hy, hz] = p.a, lit = p.mat.pattern.lit ?? 0.3;
  for (const [ax, sgn] of [[0, 1], [0, -1], [2, 1], [2, -1]]) {
    const w = ax === 0 ? hz : hx, face = 4 * w * hy, nu = Math.max(1, Math.round((2 * w) / 20)), nv = Math.max(1, Math.round((2 * hy) / 20));   // a facade glows as a few broad sources
    for (let i = 0; i < nu; i++) for (let j = 0; j < nv; j++) {
      const l = [0, -hy + (2 * hy * (j + 0.5)) / nv, 0]; const off = -w + (2 * w * (i + 0.5)) / nu;
      if (ax === 0) { l[0] = sgn * (hx + 0.4); l[2] = off; } else { l[2] = sgn * (hz + 0.4); l[0] = off; }
      out.push({ pos: add(p.pos, qrot(p.q, l)), size: Math.min(w / nu, hy / nv), area: (face / (nu * nv)) * lit * 0.5 });
    }
  }
  return out;
}
export function lightSamples(/** @type {any} */ S, { step = 0.6, max = 240, cutoff = 0.02 } = {}) {
  let L = [];
  for (const p of S.prims) {
    const m = p.mat;
    if (!(m.power > 0) || !m.emit) continue;
    const c = linHex(m.emit), smp = m.glows ? emitterSamples(p, step) : m.pattern.kind === 'windows' ? windowSamples(p, step) : [];
    const total = m.glows ? smp.reduce((a, s) => a + s.area, 0) : 1;   // a glowing part: power = its whole output at 1 m
    for (const s of smp) { const pw = (m.power * s.area) / total; L.push({ pos: s.pos, size: s.size, rgb: c.map((v) => v * pw), src: p.id, w: pw }); }
  }
  // merge the weakest neighbours until the budget fits (sum power, power-weighted position)
  while (L.length > max) {
    L.sort((a, b) => a.w - b.w);
    const a = L.shift(); let bi = 0, bd = 1e9;
    for (let i = 0; i < L.length; i++) { const d = len(sub(L[i].pos, a.pos)); if (d < bd) { bd = d; bi = i; } }
    const b = L[bi], w = a.w + b.w;
    L[bi] = { pos: a.pos.map((v, k) => (v * a.w + b.pos[k] * b.w) / w), size: Math.max(a.size, b.size, bd / 2), rgb: a.rgb.map((v, k) => v + b.rgb[k]), src: b.src, w };
  }
  for (const l of L) { const peak = Math.max(...l.rgb); l.reach = Math.max(l.size * 2, Math.sqrt(peak / cutoff)); }
  return L;
}

// ---------------------------------------------------------------- palette rows: every colour the shading model can produce
function oklab(/** @type {number[]} */ c) {
  const l = Math.cbrt(0.4122214708 * c[0] + 0.5363325363 * c[1] + 0.0514459929 * c[2]), m = Math.cbrt(0.2119034982 * c[0] + 0.6806995451 * c[1] + 0.1073969566 * c[2]), s = Math.cbrt(0.0883024619 * c[0] + 0.2817188376 * c[1] + 0.6299787005 * c[2]);
  return [0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s];
}
/** up to 4 light families: the emitters' colours, merged by OKLab distance, weighted by power */
export function lightFamilies(/** @type {any[]} */ lights, n = 4) {
  let fam = [];
  for (const l of lights) { const pk = Math.max(...l.rgb, 1e-6), c = l.rgb.map((v) => v / pk), same = fam.find((f) => Math.abs(f.c[0] - c[0]) + Math.abs(f.c[1] - c[1]) + Math.abs(f.c[2] - c[2]) < 0.03); if (same) same.w += l.w; else fam.push({ c, w: l.w }); }
  while (fam.length > n) {
    let bi = 0, bj = 1, bd = 1e9;
    for (let i = 0; i < fam.length; i++) for (let j = i + 1; j < fam.length; j++) { const a = oklab(fam[i].c), b = oklab(fam[j].c), d = Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]); if (d < bd) { bd = d; bi = i; bj = j; } }
    const a = fam[bi], b = fam[bj], w = a.w + b.w;
    fam[bi] = { c: a.c.map((v, k) => (v * a.w + b.c[k] * b.w) / w), w }; fam.splice(bj, 1);
  }
  return fam.map((f) => f.c);
}
function dedupe(/** @type {number[][]} */ cols) {
  const out = [];
  for (const c of cols) if (!out.some((o) => Math.abs(o[0] - c[0]) + Math.abs(o[1] - c[1]) + Math.abs(o[2] - c[2]) < 0.02)) out.push(c);
  return out;
}
export function paletteRows(/** @type {any} */ S, /** @type {number[][]} */ fams) {
  const air = S.env, amb = linHex(air.skyAmbient).map((v, i) => (v + linHex(air.groundAmbient)[i]) * 0.5 * air.ambient * (air.exposure ?? 1)), fog = linHex(air.fog), ex = air.exposure ?? 1;
  const toS = (/** @type {number[]} */ c) => c.map(srgb);
  const rows = [], rowOf = new Map();
  for (const m of S.mats) {
    if (m.glows) continue;
    const cols = [];
    for (const h of m.ramp) {
      const a = linHex(h), base = [0.5, 1.6].map((k) => a.map((v, i) => v * amb[i] * k));
      cols.push(...base);
      for (const f of fams) for (const s of [0.5, 2.5]) cols.push(a.map((v, i) => v * (amb[i] + f[i] * s * ex)));
      for (const k of [0.6]) cols.push(base[1].map((v, i) => v * (1 - k) + fog[i] * k));
    }
    rowOf.set(m, rows.length); rows.push(dedupe(cols.map(toS)).slice(0, PAL_W));
  }
  // emitter rows (a glowing material, or a window pattern's lit cells): dim to core
  for (const m of S.mats) {
    if (!m.emit) continue;
    const e = linHex(m.emit), cols = [0.25, 0.5, 0.8, 1].map((k) => e.map((v) => v * k));
    cols.push(e.map((v) => v * 0.5 + 0.5), e.map((v) => v * 0.2 + 0.8));
    for (const f of fams) cols.push(e.map((v, i) => Math.min(1, v + f[i] * 0.6)));
    m.emitRow = rows.length; rows.push(dedupe(cols.map(toS)));
  }
  // the sky: its gradient, the cloud deck, all tinted by each family's scatter
  const top = linHex(air.top), hor = linHex(air.horizon), sky = [0, 0.25, 0.5, 0.75, 1].map((k) => top.map((v, i) => v + (hor[i] - v) * k));
  if (air.cloud > 0) sky.push(linHex(air.cloudLit), linHex(air.cloudDark));
  sky.push(fog);
  const skyCols = [...sky];
  for (const f of fams) for (const s of [0.15, 0.5]) for (const c of sky) skyCols.push(c.map((v, i) => v + f[i] * s));
  const skyRow = rows.length; rows.push(dedupe(skyCols.map(toS)).slice(0, PAL_W));
  return { rows, rowOf, skyRow };
}

// ---------------------------------------------------------------- packing into textures
export function pack(/** @type {any} */ S) {
  const lights = lightSamples(S), fams = sceneFamilies(S), { rows, rowOf, skyRow } = paletteRows(S, fams);
  const np = S.prims.length, PRIMS = new Float32Array(Math.ceil((np * 5) / TEX_W) * TEX_W * 4 || TEX_W * 4);
  const lo = [1e9, 1e9, 1e9], hi = [-1e9, -1e9, -1e9];
  S.prims.forEach((p, i) => {
    const m = p.mat, o = i * 5 * 4;
    PRIMS.set([p.type, m.index, m.emitRow ?? 0, 0], o); PRIMS.set([...p.pos, 0], o + 4); PRIMS.set(p.q, o + 8); PRIMS.set(p.a, o + 12); PRIMS.set([p.polyOff ?? 0, p.polyN ?? 0, 0, 0], o + 16);
    for (let k = 0; k < 3; k++) { lo[k] = Math.min(lo[k], p.pos[k] - p.bound); hi[k] = Math.max(hi[k], p.pos[k] + p.bound); }
  });
  const PAT = { plain: 0, windows: 1, courses: 2, panels: 3, grime: 4, stripes: 5 };
  const MATS = new Float32Array(Math.max(1, Math.ceil((S.mats.length * 4) / TEX_W)) * TEX_W * 4);
  S.mats.forEach((m, i) => {
    const pt = m.pattern, o = i * 16, e = m.emit ? linHex(m.emit) : [0, 0, 0];
    const cell = pt.cell ?? [1, 1], pp = pt.kind === 'windows' ? [cell[0], cell[1], pt.lit ?? 0.3, pt.blink ?? 0] : pt.kind === 'grime' ? [pt.cell ?? 0.25, pt.amount ?? 0.5, 0, 0] : pt.kind === 'stripes' ? [pt.width ?? 0.4, 0, 0, 0] : [cell[0], cell[1], 0, 0];
    MATS.set([m.glows ? (m.emitRow ?? 0) : rowOf.get(m), m.glows ? 1 : m.ramp.length, /** @type {any} */ (PAT)[pt.kind] ?? 0, (pt.seed ?? i * 97 + 13)], o);
    MATS.set([...e, m.glows ? 1 : 0], o + 4); MATS.set([m.spec, m.rough, m.refl, m.outline], o + 8); MATS.set(pp, o + 12);
  });
  // a glowing material's albedo lookups read its emitter row; ramp count 1 keeps k = 0
  const LIGHTS = new Float32Array(Math.max(1, Math.ceil((lights.length * 3) / TEX_W)) * TEX_W * 4);
  lights.forEach((l, i) => { LIGHTS.set([...l.pos, l.size], i * 12); LIGHTS.set([...l.rgb, l.reach], i * 12 + 4); LIGHTS.set([l.src, 0, 0, 0], i * 12 + 8); });
  const POLY = new Float32Array(Math.max(1, Math.ceil(S.polys.length / TEX_W)) * TEX_W * 4);
  S.polys.forEach((/** @type {number[]} */ p, /** @type {number} */ i) => POLY.set([p[0], p[1], 0, 0], i * 4));
  // the XZ grid: the coarsest one (to 384²) whose busiest cell lists ≤ 48 primitives
  lo[0] -= 0.1; lo[2] -= 0.1; hi[0] += 0.1; hi[2] += 0.1; lo[1] -= 0.1; hi[1] += 0.1;
  let grid = null;
  for (const n of [8, 16, 24, 32, 48, 64, 96, 128, 192, 256, 384]) {
    const gx = n, gz = n, cells = Array.from({ length: gx * gz }, () => /** @type {number[]} */ ([]));
    const sx = (hi[0] - lo[0]) / gx, sz = (hi[2] - lo[2]) / gz;
    S.prims.forEach((/** @type {any} */ p, /** @type {number} */ i) => {
      const x0 = Math.max(0, Math.floor((p.pos[0] - p.bound - lo[0]) / sx)), x1 = Math.min(gx - 1, Math.floor((p.pos[0] + p.bound - lo[0]) / sx));
      const z0 = Math.max(0, Math.floor((p.pos[2] - p.bound - lo[2]) / sz)), z1 = Math.min(gz - 1, Math.floor((p.pos[2] + p.bound - lo[2]) / sz));
      for (let z = z0; z <= z1; z++) for (let x = x0; x <= x1; x++) cells[z * gx + x].push(i);
    });
    const busiest = Math.max(...cells.map((c) => c.length));
    grid = { n: [gx, gz], cells, busiest };
    if (busiest <= 48) break;
  }
  if (!grid || grid.busiest > 48) throw new Error(`pack: a grid cell lists ${grid?.busiest} primitives (max 48): spread the scene or merge small parts`);
  const total = grid.cells.reduce((s, c) => s + c.length, 0);
  const GRID = new Float32Array(Math.ceil(grid.cells.length / TEX_W) * TEX_W * 4), LIST = new Float32Array(Math.max(1, Math.ceil(total / TEX_W)) * TEX_W * 4);
  let at = 0;
  grid.cells.forEach((c, i) => { GRID.set([at, c.length, 0, 0], i * 4); for (const k of c) LIST[(at++) * 4] = k; });
  const PAL = new Uint8Array(PAL_W * rows.length * 4);
  rows.forEach((r, y) => r.forEach((c, x) => PAL.set([...c.map((v) => Math.round(v * 255)), 255], (y * PAL_W + x) * 4)));
  return { prims: PRIMS, mats: MATS, lights: LIGHTS, poly: POLY, gridTex: GRID, list: LIST, pal: PAL, palRows: rows.length, numLights: lights.length,
    gridMin: lo, gridMax: hi, gridN: grid.n, busiest: grid.busiest, skyRow, fams, lightList: lights, texW: TEX_W, palW: PAL_W };
}

/** build a frame's scene from a scene module's build function */
export function buildFrame(/** @type {(S: any) => void} */ build, /** @type {number} */ f, /** @type {any} */ probe) {
  const fps = probe?.fps ?? 30, seconds = probe?.seconds ?? 4, NF = Math.round(fps * seconds), fi = ((f % NF) + NF) % NF;
  const S = createScene(fi / fps, fi);
  S.out.fps = fps; S.out.seconds = seconds;
  build(S);
  return S;
}

/** a primitive's world bounding box [[min], [max]] from its rotated extents */
export function aabb(/** @type {any} */ p) {
  const a = p.a, ax = [qrot(p.q, [1, 0, 0]), qrot(p.q, [0, 1, 0]), qrot(p.q, [0, 0, 1])];
  let ext;
  if (p.type === PRIM.box) ext = [0, 1, 2].map((k) => Math.abs(ax[0][k]) * a[0] + Math.abs(ax[1][k]) * a[1] + Math.abs(ax[2][k]) * a[2]);
  else if (p.type === PRIM.cyl) ext = [0, 1, 2].map((k) => Math.abs(ax[1][k]) * a[1] + Math.hypot(ax[0][k], ax[2][k]) * a[0]);
  else if (p.type === PRIM.capsule) ext = [0, 1, 2].map((k) => Math.abs(ax[0][k]) * a[0] + a[1]);
  else if (p.type === PRIM.torus) ext = [0, 1, 2].map((k) => Math.hypot(ax[0][k], ax[1][k]) * a[0] + a[1]);
  else ext = [p.bound, p.bound, p.bound];
  return [p.pos.map((v, k) => v - ext[k]), p.pos.map((v, k) => v + ext[k])];
}

/** the light families from every glowing material the scene defines (used or not this frame): the palette never
 *  changes when a beacon blinks or a tube flickers */
export const sceneFamilies = (/** @type {any} */ S) => lightFamilies(S.mats.filter((/** @type {any} */ m) => m.emit && m.power > 0).map((/** @type {any} */ m) => ({ rgb: linHex(m.emit), w: 1 })));

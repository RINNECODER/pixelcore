// pxrt/checks — what a scene must hold before a frame is rendered, and what each rendered frame must hold.
// Every failure names the thing, the rule and the fix. `node checks.mjs <scene.js>` runs the scene rules alone.
import fs from 'node:fs';
import { buildFrame, primDist, aabb, lightSamples, sceneFamilies, paletteRows } from './scene.js';

const BANNED_SRC = [
  [/\b(TODO|FIXME|XXX|HACK)\b/, 'an unfinished marker'],
  [/\b(placeholder|lorem|ipsum|dummy|foo|bar\d|test(Box|Mat|Color|Light))\b/i, 'a placeholder name'],
  [/Math\.random|Date\.now|performance\.now|new Date/, 'an unseeded or clock-driven value: a frame must be a pure function of S.t'],
  [/\baddLight\b|\bpointLight\b|\bfakeLight\b/, 'a light with no geometry: give the source an emissive material'],
  [/\bshade\s*:|\bshadow\s*:\s*['"#]|\bpaint(ed)?Shade\b/, 'painted shade: shade comes from the trace'],
];
const sub3 = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a.map((v, i) => v - b[i]), dot = (/** @type {number[]} */ a, /** @type {number[]} */ b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const norm = (/** @type {number[]} */ v) => { const l = Math.hypot(...v); return v.map((x) => x / l); }, cross = (/** @type {number[]} */ a, /** @type {number[]} */ b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const BANNED_NAMES = /^(test|tmp|temp|placeholder|default|mat\d*|material\d*|new|untitled|foo|box|thing)$/i;

/** @returns {{ fails: string[], notes: string[] }} */
export function checkScene(/** @type {string} */ file, /** @type {(S: any) => void} */ build) {
  const fails = [], notes = [];
  const src = fs.readFileSync(file, 'utf8');
  src.split('\n').forEach((line, i) => { for (const [re, why] of BANNED_SRC) if (re.test(line.replace(/\/\/.*$/, ''))) fails.push(`${file}:${i + 1}: ${why}: ${line.trim().slice(0, 90)}`); });
  const probe = buildFrame(build, 0, null).out, NF = Math.round(probe.fps * probe.seconds);
  const S0 = buildFrame(build, 0, probe), S0b = buildFrame(build, 0, probe), Sl = buildFrame(build, NF - 1, probe), S1 = buildFrame(build, 1, probe);
  // purity: the same frame twice is the same scene
  const sig = (/** @type {any} */ S) => JSON.stringify(S.prims.map((/** @type {any} */ p) => [p.type, p.mat.name, p.pos.map((/** @type {number} */ v) => v.toFixed(5)), p.q.map((/** @type {number} */ v) => v.toFixed(5)), p.a]));
  if (sig(S0) !== sig(S0b)) fails.push('purity: building frame 0 twice gives two scenes: hidden state in the scene module (a counter, a cache, a mutated array)');
  // motion: every frame → the next (the last → the first included) moves each part about as much as it usually moves;
  // a jump (a pop, a loop that does not close) is allowed only where nobody sees it: outside the camera at both ends
  if (NF > 1) {
    const frames = Array.from({ length: NF }, (_, k) => (k === 0 ? S0 : k === NF - 1 ? Sl : k === 1 ? S1 : buildFrame(build, k, probe)));
    const counts = new Set(frames.map((S) => S.prims.length));
    if (counts.size > 1) fails.push(`motion: the number of primitives changes between frames (${[...counts].join(', ')}): keep every part in every frame; switch a material to hide one`);
    else {
      const c = S0.cam, F = norm(sub3(c.look, c.pos)), R = norm(cross(F, [0, 1, 0])), U = cross(R, F), th = Math.tan((c.fov * Math.PI) / 360) * 1.15, asp = probe.w / probe.h;
      const seen = (/** @type {number[]} */ p, /** @type {number} */ r) => { const d = sub3(p, c.pos), z = dot(d, F); return z > -r && Math.abs(dot(d, R)) - r < z * th * asp && Math.abs(dot(d, U)) - r < z * th; };
      const moved = (/** @type {any} */ p, /** @type {any} */ q) => Math.hypot(...sub3(p.pos, q.pos)) + p.bound * 2 * Math.hypot(...p.q.map((/** @type {number} */ v, /** @type {number} */ k) => Math.abs(v) - Math.abs(q.q[k])));
      const jumps = new Map();
      for (let i = 0; i < S0.prims.length; i++) {
        if (S0.prims[i].respawns) continue;   // a particle that starts over (rain, steam): declared, so its reset is meant
        const d = frames.map((S, k) => moved(S.prims[i], frames[(k + 1) % NF].prims[i])), sorted = [...d].sort((a, b) => a - b), typical = sorted[NF >> 1];
        d.forEach((v, k) => {
          if (v <= typical * 4 + 0.05) return;
          const a = frames[k].prims[i], b = frames[(k + 1) % NF].prims[i];
          if (!seen(a.pos, a.bound) && !seen(b.pos, b.bound)) return;
          const key = `${a.mat.name}@${k === NF - 1 ? 'the loop seam' : `frame ${k}`}`;
          if (!jumps.has(key)) jumps.set(key, `motion: "${a.mat.name}" at [${a.pos.map((/** @type {number} */ x) => x.toFixed(1))}] jumps ${v.toFixed(2)} m at ${k === NF - 1 ? 'the loop seam (last → first frame)' : `frame ${k} → ${k + 1}`} (it usually moves ${typical.toFixed(2)} m) in view: drive it with S.phase(cycles) so it closes, or wrap it out of sight`);
        });
      }
      fails.push(...[...jumps.values()].slice(0, 12));
    }
  }
  // materials: none left over, none named like a placeholder
  for (const m of S0.mats) {
    if (BANNED_NAMES.test(m.name)) fails.push(`material "${m.name}": a placeholder name; name it for what it is (wet-concrete, sodium-tube …)`);
    if (!m.used) fails.push(`material "${m.name}": defined, never used: delete it or put it on something`);
    if (m.ramp && m.ramp.length < 3) notes.push(`material "${m.name}": a ${m.ramp.length}-step ramp; 3–5 steps give the light something to model`);
  }
  // light: only from emissive geometry; each glowing material must produce samples
  const L = lightSamples(S0), srcs = new Set(L.map((l) => S0.prims[l.src]?.mat.name));
  for (const m of S0.mats) if (m.power > 0 && m.used && !srcs.has(m.name) && m.glows) notes.push(`material "${m.name}": glows but no light sample survived the merge (too weak beside the others)`);
  if (!L.length) fails.push('light: nothing emits: the scene is lit by the sky alone; give its sources (lamps, signs, windows, screens) emissive materials');
  const fams = sceneFamilies(S0), { rows } = paletteRows(S0, fams);
  const pal = new Set(rows.flat().map((c) => c.map((v) => Math.round(v * 255)).join(',')));
  if (pal.size > 1024) fails.push(`palette: ${pal.size} colours (max 1024): fewer materials, shorter ramps or fewer light colours`);
  notes.push(`${S0.prims.length} primitives, ${S0.mats.length} materials, ${L.length} light samples in ${fams.length} light families, palette ${pal.size} colours`);
  // support: everything rests on something, down to an anchor (touching the lowest level, or anchor: 'why'); floats: 'why' is exempt
  const P = S0.prims, n = P.length, box = P.map(aabb), minY = Math.min(...box.map((b) => b[0][1]));
  const parent = Array.from({ length: n }, (_, i) => i), find = (/** @type {number} */ i) => { while (parent[i] !== i) i = parent[i] = parent[parent[i]]; return i; };
  // contact: sample the overlap of the two boxes (grown 2 cm); a point within a grid step of both surfaces is a touch
  const touches = (/** @type {any} */ a, /** @type {any} */ b) => {
    const A = box[a.id], B = box[b.id], lo = [0, 1, 2].map((k) => Math.max(A[0][k], B[0][k]) - 0.02), hi = [0, 1, 2].map((k) => Math.min(A[1][k], B[1][k]) + 0.02);
    if (lo.some((v, k) => v > hi[k])) return false;
    const N = 7, st = hi.map((v, k) => (v - lo[k]) / (N - 1)), e = Math.max(0.02, Math.hypot(...st) * 0.6);
    for (let i = 0; i < N; i++) for (let j = 0; j < N; j++) for (let k = 0; k < N; k++) {
      const w = [lo[0] + st[0] * i, lo[1] + st[1] * j, lo[2] + st[2] * k];
      if (primDist(a, w) <= e && primDist(b, w) <= e) return true;
    }
    return false;
  };
  const solid = P.filter((/** @type {any} */ p) => !p.floats);
  for (let x = 0; x < solid.length; x++) for (let y = x + 1; y < solid.length; y++) {
    const a = solid[x], b = solid[y];
    if (find(a.id) !== find(b.id) && touches(a, b)) parent[find(a.id)] = find(b.id);
  }
  const anchored = new Set(solid.filter((/** @type {any} */ p) => p.anchor || box[p.id][0][1] <= minY + 1).map((/** @type {any} */ p) => find(p.id)));
  const loose = solid.filter((/** @type {any} */ p) => !anchored.has(find(p.id)));
  const groups = new Map(); for (const p of loose) (groups.get(find(p.id)) ?? groups.set(find(p.id), []).get(find(p.id))).push(p);
  for (const g of groups.values()) fails.push(`support: ${g.length} primitive(s) of "${g[0].mat.name}" at [${g[0].pos.map((/** @type {number} */ v) => v.toFixed(1))}] rest on nothing: connect them (a bracket, a leg, a cable) or say floats: 'why'`);
  return { fails, notes };
}

/** pixel rules on a rendered RGB frame */
export function checkPixels(/** @type {Uint8Array} */ rgb, /** @type {number} */ W, /** @type {number} */ H) {
  const key = (/** @type {number} */ i) => (rgb[i * 3] << 16) | (rgb[i * 3 + 1] << 8) | rgb[i * 3 + 2];
  const cols = new Set(); let lone = 0;
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const i = y * W + x, k = key(i); cols.add(k);
    if (x && y && x < W - 1 && y < H - 1 && key(i - 1) !== k && key(i + 1) !== k && key(i - W) !== k && key(i + W) !== k) lone++;
  }
  return { colours: cols.size, lone: lone / (W * H) };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const file = process.argv[2];
  if (!file) { console.log('usage: node checks.mjs <scene.js>'); process.exit(2); }
  const { fails, notes } = checkScene(file, (await import(new URL(file, `file://${process.cwd()}/`).href)).default);
  for (const n of notes) console.log(`note  ${n}`);
  for (const f of fails) console.log(`FAIL  ${f}`);
  console.log(fails.length ? `${fails.length} failure(s)` : 'scene checks: ok');
  process.exit(fails.length ? 1 : 0);
}

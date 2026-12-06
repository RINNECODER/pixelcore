// Megacity rooftop at night, in rain — the first full pxrt scene. Every surface is geometry; every light is an emitter.
// Metres; the camera stands on the roof at eye height, looking over the parapet at the city.

const rng = (seed) => () => { seed = (seed + 0x6d2b79f5) | 0; let t = Math.imul(seed ^ (seed >>> 15), 1 | seed); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
// abstract signage strokes on a 4×4 grid: they read as lettering and mean nothing
const GLYPHS = [
  [[2, 0, 2, 1], [0, 1, 4, 1], [2, 1, 2, 4], [2, 2, 0, 4], [2, 2, 4, 4]], [[0, 1, 4, 1], [3, 0, 3, 4], [3, 1, 0, 4]],
  [[0, 0, 1, 1], [0, 2, 1, 3], [0, 4, 4, 1]], [[0, 0, 4, 0], [4, 0, 4, 4], [4, 4, 0, 4], [0, 4, 0, 0], [0, 2, 4, 2]],
  [[0, 0, 4, 0], [2, 0, 2, 4], [0, 4, 4, 4]], [[2, 0, 0, 4], [2, 0, 4, 4], [1, 2, 3, 2]],
];

export default function build(S) {
  S.frame({ w: 640, h: 360, fps: 30, seconds: 6 });
  const NF = 180, f = S.f;
  S.camera({ pos: [0, 1.65, -1.5], look: [0, 9, 60], fov: 52 });
  S.air({ top: '#07040f', horizon: '#4a1a5a', skyAmbient: '#7a6ab0', groundAmbient: '#4a3a60', ambient: 0.4, exposure: 5,
    fog: '#3a1a4a', fogDensity: 0.006, fogStart: 25, scatter: 0.0006, cloud: 0.55, cloudLit: '#8a3068', cloudDark: '#1c0f30', far: 700 });

  // ---------------------------------------------------------------- materials (ramp = the surface in white light)
  const M = {
    roof: S.material('wet-roof-tar', { ramp: ['#2c2834', '#3e3848', '#524a5e'], pattern: { kind: 'grime', cell: 0.7, amount: 0.35 }, refl: 0.12, spec: 0.5, rough: 0.4 }),
    puddle: S.material('puddle-water', { ramp: ['#1a1824', '#24202e', '#2e2a3a'], refl: 0.92, spec: 1, rough: 0.05 }),
    concrete: S.material('parapet-concrete', { ramp: ['#4a4452', '#625a6c', '#7c7486'], pattern: { kind: 'courses', cell: [1.2, 0.3] }, outline: 0.25 }),
    wall: S.material('building-wall', { ramp: ['#2a2632', '#38323f', '#48404f'], pattern: { kind: 'panels', cell: [3, 3] } }),
    steel: S.material('painted-steel', { ramp: ['#3a4250', '#56606e', '#76808e'], pattern: { kind: 'panels', cell: [0.6, 0.6] }, spec: 0.5, rough: 0.4, outline: 0.3 }),
    rust: S.material('rusted-steel', { ramp: ['#40261e', '#64402c', '#8a5a3a', '#a87850'], pattern: { kind: 'grime', cell: 0.08, amount: 0.8 }, outline: 0.3 }),
    grille: S.material('fan-grille', { ramp: ['#121418', '#1e2228', '#2c323a'] }),
    brick: S.material('hut-brick', { ramp: ['#4a2e30', '#64403e', '#7e5450', '#9a6a62'], pattern: { kind: 'courses', cell: [0.3, 0.1] }, outline: 0.25 }),
    door: S.material('door-steel', { ramp: ['#283038', '#38444e', '#4c5a66'], pattern: { kind: 'panels', cell: [0.45, 0.5] }, spec: 0.6 }),
    wood: S.material('tank-staves', { ramp: ['#3a281c', '#563c28', '#745236', '#946c48'], pattern: { kind: 'courses', cell: [0.25, 3] } }),
    crate: S.material('crate-plywood', { ramp: ['#4a3a2a', '#66503a', '#84684c'], pattern: { kind: 'panels', cell: [0.4, 0.4] }, outline: 0.3 }),
    pipe: S.material('pipe-galvanised', { ramp: ['#3c4048', '#5a6068', '#7c848c'], spec: 0.8, rough: 0.25 }),
    cable: S.material('rubber-cable', { ramp: ['#101014', '#1a1a20', '#26262e'], spec: 0.4 }),
    deadTube: S.material('unlit-tube-glass', { ramp: ['#2a1a28', '#3e2638', '#563450'], spec: 0.9, rough: 0.1 }),
    signBack: S.material('sign-backing', { ramp: ['#141018', '#1e1824', '#2a2232'], pattern: { kind: 'panels', cell: [0.8, 0.8] } }),
    coat: S.material('wax-coat', { ramp: ['#18161e', '#24202c', '#34303e'], spec: 0.6, rough: 0.35, outline: 0.4 }),
    skin: S.material('skin', { ramp: ['#5a3a32', '#7a5244', '#9a6c58'], outline: 0.4 }),
    
    canopy: S.material('umbrella-canopy', { ramp: ['#1a2a34', '#26404c', '#345a68'], spec: 0.9, rough: 0.1, refl: 0.35 }),
    car: S.material('car-body', { ramp: ['#1e1c26', '#302c3a', '#46425a'], spec: 0.9, rough: 0.15, refl: 0.3 }),
    rain: S.material('rain-drop', { ramp: ['#4a5070', '#7880a8', '#aab2d8'], spec: 1, rough: 0.05 }),
    towerA: S.material('tower-grid-sodium', { ramp: ['#1a1c28', '#262a3a', '#343a4e'], pattern: { kind: 'windows', cell: [2.2, 3.4], lit: 0.32, blink: 0.25, emit: '#ffb35a', power: 0.0012 } }),
    towerB: S.material('tower-grid-cyan', { ramp: ['#161a26', '#20283a', '#2c364c'], pattern: { kind: 'windows', cell: [1.6, 3.4], lit: 0.26, blink: 0.2, emit: '#6ee6ff', power: 0.0012 } }),
    towerC: S.material('tower-grid-magenta', { ramp: ['#1c1624', '#2a2034', '#3a2c46'], pattern: { kind: 'windows', cell: [3.2, 3.4], lit: 0.22, blink: 0.3, emit: '#ff6ab4', power: 0.0012 } }),
    glass: S.material('curtain-glass', { ramp: ['#101420', '#18202e', '#222c3e'], pattern: { kind: 'windows', cell: [1.8, 3.4], lit: 0.12, blink: 0.1, emit: '#9fd8ff', power: 0.002 }, refl: 0.55, spec: 1, rough: 0.1 }),
    pink: S.material('pink-neon', { emit: '#ff3d9a', power: 5 }),
    cyan: S.material('cyan-neon', { emit: '#38e8ff', power: 3 }),
    amber: S.material('amber-lamp', { emit: '#ffae48', power: 3 }),
    green: S.material('green-neon', { emit: '#44ff8a', power: 0.5 }),
    screen: S.material('ad-screen', { emit: '#b04cff', power: 12 }),
    screen2: S.material('ad-screen-warm', { emit: '#ff7a3a', power: 12 }),
    holo: S.material('hologram-koi', { emit: '#4af2ff', power: 25 }),
    holoSpot: S.material('hologram-koi-spots', { emit: '#ff5ab0', power: 8 }),
    beacon: S.material('red-beacon', { emit: '#ff2a2a', power: 4 }),
    head: S.material('headlight', { emit: '#e8f4ff', power: 3 }),
    tail: S.material('taillight', { emit: '#ff3030', power: 1.5 }),
    vend: S.material('vending-glow', { emit: '#8ae6ff', power: 4 }),
    
  };

  // ---------------------------------------------------------------- the city: towers on a jittered grid
  const r = rng(41);
  const towerMats = [M.towerA, M.towerB, M.towerC, M.glass, M.towerA, M.towerB];
  const towers = [];
  for (let row = 0; row < 7; row++) {
    const z = 55 + row * 42 + row * row * 6, span = 60 + z * 0.75;
    for (let x = -span; x < span;) {
      const w = 14 + r() * 16, d = 14 + r() * 16, h = 12 + r() * (40 + row * 22), cx = x + w / 2, cz = z + r() * 18;
      x += w + 4 + r() * 12;
      if (Math.abs(cx + 14) < 10 && row === 0) continue;    // the koi's projector tower stands there
      towers.push({ cx, cz, w, d, h, mat: towerMats[Math.floor(r() * towerMats.length)], near: row < 3, k: towers.length });
    }
  }
  towers.push({ cx: -14, cz: 64, w: 16, d: 16, h: 6, mat: M.towerB, near: true, projector: true, k: towers.length });
  const BASE = -80;
  for (const t of towers) {
    const top = t.h, H = top - BASE;
    S.box(t.mat, { at: [t.cx, BASE + H / 2, t.cz], size: [t.w, H, t.d] });
    const rr = rng(t.k * 13 + 5);
    let tw = t.w, td = t.d, ty = top;
    // setbacks
    const tiers = t.projector ? 0 : Math.floor(rr() * 3);
    for (let k = 0; k < tiers; k++) { tw *= 0.62 + rr() * 0.18; td *= 0.62 + rr() * 0.18; const th = 4 + rr() * 10; S.box(t.mat, { at: [t.cx, ty + th / 2, t.cz], size: [tw, th, td] }); ty += th; }
    // roof trim that glows on some towers
    if (rr() < 0.35 && t.near) S.box([M.pink, M.cyan, M.amber][Math.floor(rr() * 3)], { at: [t.cx, top + 0.15, t.cz - t.d / 2 + 0.2], size: [t.w, 0.3, 0.3] });
    // crown: an antenna with a beacon, or a rooftop tank, or plant boxes
    const crown = rr();
    if (crown < 0.4) {
      const ah = 6 + rr() * 14;
      S.capsule(M.steel, { from: [t.cx, ty, t.cz], to: [t.cx, ty + ah, t.cz], r: 0.25 });
      const on = (f + t.k * 7) % 60 < 12;
      S.sphere(on ? M.beacon : M.deadTube, { at: [t.cx, ty + ah + 0.5, t.cz], r: 0.6 });
    } else if (crown < 0.65 && t.near) {
      S.cyl(M.wood, { at: [t.cx + tw * 0.2, ty + 2.5, t.cz], r: 2, h: 5 });
    } else if (crown < 0.9) {
      S.box(M.steel, { at: [t.cx - tw * 0.15, ty + 1.5, t.cz + td * 0.1], size: [tw * 0.4, 3, td * 0.4] });
    }
    // a billboard on the face toward the camera, on near towers
    if (t.near && rr() < 0.3 && t.h > 30) {
      const bw = Math.min(t.w * 0.8, 16), bh = bw * 0.55, by = top - bh - 4 - rr() * 10;
      S.box(M.steel, { at: [t.cx, by, t.cz - t.d / 2 - 0.3], size: [bw + 1, bh + 1, 0.6] });
      S.box(rr() < 0.5 ? M.screen : M.screen2, { at: [t.cx, by, t.cz - t.d / 2 - 0.62], size: [bw, bh, 0.1] });
    }
    // a vertical neon banner hung off a corner
    if (t.near && rr() < 0.4 && t.h > 20) {
      const side = rr() < 0.5 ? -1 : 1, bx = t.cx + side * (t.w / 2 + 1.2), bz = t.cz - t.d / 2 + 1.5, n = 3 + Math.floor(rr() * 3), bh = n * 3.2 + 1;
      const by = top - 3 - bh / 2 - rr() * 6;
      S.box(M.signBack, { at: [bx, by, bz], size: [2.4, bh, 0.4] });
      S.box(M.steel, { at: [bx - side * 0.8, by, bz], size: [1.0, 0.3, 0.3] });
      const tube = [M.pink, M.cyan, M.green, M.amber][Math.floor(rr() * 4)];
      for (let g = 0; g < n; g++) for (const [a, b, c, d] of GLYPHS[(t.k + g) % GLYPHS.length]) {
        const gx = bx - 0.8, gy = by + bh / 2 - 1 - g * 3.2;
        const p0 = [gx + a * 0.4, gy - b * 0.55, bz - 0.3], p1 = [gx + c * 0.4, gy - d * 0.55, bz - 0.3];
        if (Math.hypot(p1[0] - p0[0], p1[1] - p0[1]) > 0.01) S.capsule(tube, { from: p0, to: p1, r: 0.1 });
      }
    }
  }
  // the hologram projector on its low tower
  S.cyl(M.steel, { at: [-14, 6.6, 64], r: 1.2, h: 1.2 });
  S.cyl(M.cyan, { at: [-14, 7.3, 64], r: 0.6, h: 0.2 });

  // ---------------------------------------------------------------- the hologram koi, swimming in place above it
  {
    const ph = S.phase(2) * Math.PI * 2, bob = Math.sin(S.phase(1) * Math.PI * 2) * 0.8;
    const L = 18, cx = -14, cy = 22 + bob, cz = 64, n = 16;
    const spine = (s) => [cx - L / 2 + s * L, cy + (0.3 + 2.2 * s * s) * Math.sin(Math.PI * 1.8 * s - ph), cz + (0.2 + 1.2 * s * s) * Math.cos(Math.PI * 1.8 * s - ph)];
    const rad = (s) => (s < 0.18 ? 1.1 + 1.4 * Math.sqrt(s / 0.18) : 2.5 * Math.pow(Math.max(0, 1 - (s - 0.18) / 0.82), 1.1) + 0.25);
    for (let i = 0; i <= n; i++) { const s = i / n; S.sphere(M.holo, { at: spine(s), r: rad(s), floats: 'a hologram' }); }
    for (const s of [0.3, 0.42, 0.58]) { const p = spine(s); S.sphere(M.holoSpot, { at: [p[0], p[1] + rad(s) * 0.62, p[2] - rad(s) * 0.4], r: rad(s) * 0.45, floats: 'a hologram' }); }
    const tp = spine(1), tw = Math.sin(Math.PI * 1.8 - ph) * 20;
    S.prism(M.holo, { at: tp, pts: [[0, 0], [3.4, 2.6], [2.2, 0], [3.4, -2.6]], depth: 0.25, rot: [0, 0, tw], floats: 'a hologram' });
    const fp = spine(0.28), flap = Math.sin(ph * 2) * 15;
    for (const sg of [1, -1]) S.prism(M.holo, { at: [fp[0], fp[1] - 1.2, fp[2] + sg * 1.2], pts: [[0, 0], [2.2, -1.6], [1.2, 0]], depth: 0.2, rot: [sg * (40 + flap), 0, 0], floats: 'a hologram' });
    const dp = spine(0.45);
    S.prism(M.holo, { at: [dp[0], dp[1] + 2, dp[2]], pts: [[-2, 0], [0.5, 1.8], [2, 0]], depth: 0.2, floats: 'a hologram' });
  }

  // ---------------------------------------------------------------- traffic: three lanes of hover cars
  const lanes = [{ y: 30, z: 120, n: 6, cyc: 1, dir: 1 }, { y: 20, z: 90, n: 4, cyc: 2, dir: -1 }, { y: 13, z: 48, n: 2, cyc: 1, dir: 1 }];
  lanes.forEach((ln, li) => {
    for (let i = 0; i < ln.n; i++) {
      const u = (S.phase(ln.cyc) + i / ln.n) % 1, span = 140 + ln.z * 0.6, x = ln.dir * (-span + u * 2 * span), y = ln.y + Math.sin(i * 2.3 + li) * 2;
      S.group({ at: [x, y, ln.z + (i % 2) * 6], rot: [0, ln.dir > 0 ? 0 : 180, 0] }, () => {
        S.box(M.car, { at: [0, 0, 0], size: [4.4, 0.9, 2], round: 0.3, floats: 'a hover car' });
        S.box(M.car, { at: [-0.3, 0.7, 0], size: [2.2, 0.6, 1.7], round: 0.25, floats: 'a hover car' });
        S.sphere(M.head, { at: [2.25, 0.05, 0.6], r: 0.18, floats: 'a hover car' }); S.sphere(M.head, { at: [2.25, 0.05, -0.6], r: 0.18, floats: 'a hover car' });
        S.box(M.tail, { at: [-2.22, 0.1, 0], size: [0.1, 0.18, 1.6], floats: 'a hover car' });
        S.box(li === 1 ? M.pink : M.cyan, { at: [0, -0.5, 0], size: [3.6, 0.08, 1.4], floats: 'a hover car' });
      });
    }
  });

  // ---------------------------------------------------------------- the roof we stand on
  S.box(M.wall, { at: [0, -40.3, 5], size: [40, 80, 22] });
  S.box(M.roof, { at: [0, -0.15, 5], size: [40, 0.3, 22] });
  S.box(M.concrete, { at: [0, 0.55, 15.7], size: [40, 1.1, 0.6] });
  S.box(M.concrete, { at: [-19.7, 0.55, 5], size: [0.6, 1.1, 22] });
  for (let x = -19; x <= 19; x += 2.4) S.cyl(M.steel, { at: [x, 1.6, 15.7], r: 0.045, h: 1.0 });
  S.capsule(M.steel, { from: [-19.6, 2.1, 15.7], to: [19.6, 2.1, 15.7], r: 0.05 });
  S.capsule(M.steel, { from: [-19.6, 1.6, 15.7], to: [19.6, 1.6, 15.7], r: 0.035 });
  // puddles (thin water on the tar)
  for (const [x, z, w, d] of [[-2.5, 5, 2.6, 1.2], [4.8, 7.5, 3.4, 1.6], [-6, 9.5, 2, 1], [1.5, 11.5, 3, 1.2]]) S.box(M.puddle, { at: [x, 0.005, z], size: [w, 0.01, d], round: 0.004 });

  // AC units, stacked, fans turning
  const ac = (x, y, z, s, spin) => {
    S.box(M.steel, { at: [x, y + 0.55 * s, z], size: [2.2 * s, 1.1 * s, 1.1 * s], round: 0.04 });
    S.cyl(M.grille, { at: [x - 0.35 * s, y + 0.55 * s, z - 0.56 * s], r: 0.42 * s, h: 0.04, rot: [90, 0, 0] });
    const a = S.phase(spin) * 360 / 3;   // three blades: a third of a turn is one cycle
    for (let b = 0; b < 3; b++) S.box(M.pipe, { at: [x - 0.35 * s, y + 0.55 * s, z - 0.6 * s], size: [0.7 * s, 0.12 * s, 0.02], rot: [0, 0, a * 3 + b * 120 + 30], floats: 'fan blades on their hub' });
    S.cyl(M.pipe, { at: [x - 0.35 * s, y + 0.55 * s, z - 0.6 * s], r: 0.07 * s, h: 0.06, rot: [90, 0, 0] });
    for (let k = 0; k < 6; k++) S.box(M.grille, { at: [x + 0.55 * s, y + (0.25 + k * 0.12) * s, z - 0.56 * s], size: [0.7 * s, 0.03, 0.03] });
  };
  ac(-8.5, 0, 7, 1, 6); ac(-8.3, 1.1, 7.2, 0.85, -6);
  // the cat on top: body, head, ears, a tail that swings
  {
    const cx = -8, cy = 2.05, cz = 7.2, sw = Math.sin(S.phase(6) * Math.PI * 2) * 0.12;
    S.capsule(M.cable, { from: [cx - 0.12, cy + 0.1, cz], to: [cx + 0.12, cy + 0.1, cz], r: 0.1 });
    S.sphere(M.cable, { at: [cx - 0.2, cy + 0.27, cz], r: 0.09 });
    S.box(M.cable, { at: [cx - 0.25, cy + 0.36, cz - 0.04], size: [0.03, 0.06, 0.03], rot: [0, 0, 15] }); S.box(M.cable, { at: [cx - 0.15, cy + 0.36, cz - 0.04], size: [0.03, 0.06, 0.03], rot: [0, 0, -15] });
    S.sphere(M.green, { at: [cx - 0.24, cy + 0.28, cz - 0.08], r: 0.018 }); S.sphere(M.green, { at: [cx - 0.16, cy + 0.28, cz - 0.08], r: 0.018 });
    S.capsule(M.cable, { from: [cx + 0.2, cy + 0.06, cz], to: [cx + 0.38, cy + 0.12 + sw, cz - 0.05], r: 0.025 });
  }
  // steam from the lower unit's vent: soft blobs rising on a 3 s cycle
  for (let i = 0; i < 4; i++) {
    const u = (S.phase(2) + i / 4) % 1;
    S.sphere(M.rain, { at: [-7.8 + u * 0.4, 2.3 + u * 2.2, 6.6], r: 0.08 + u * 0.18 * (1 - u) * 4, floats: 'steam', respawns: 'a puff starts again at the vent' });
  }
  // the water tank on stilts
  for (const [dx, dz] of [[-1, -1], [1, -1], [-1, 1], [1, 1]]) S.box(M.rust, { at: [-4 + dx * 0.9, 1.3, 13 + dz * 0.9], size: [0.16, 2.6, 0.16] });
  S.capsule(M.rust, { from: [-4.9, 0.5, 12.1], to: [-3.1, 2.4, 12.1], r: 0.04 }); S.capsule(M.rust, { from: [-3.1, 0.5, 12.1], to: [-4.9, 2.4, 12.1], r: 0.04 });
  S.box(M.rust, { at: [-4, 2.65, 13], size: [2.2, 0.1, 2.2] });
  S.cyl(M.wood, { at: [-4, 3.95, 13], r: 1.25, h: 2.5 });
  for (const y of [3.0, 4.0, 5.0]) S.torus(M.rust, { at: [-4, y, 13], R: 1.27, r: 0.04, rot: [90, 0, 0] });
  S.cyl(M.rust, { at: [-4, 5.3, 13], r: 1.35, h: 0.2, round: 0.05 });
  for (let y = 0.3; y < 5; y += 0.35) S.box(M.rust, { at: [-2.6, y, 12.2], size: [0.4, 0.03, 0.03] });
  S.box(M.rust, { at: [-2.8, 2.6, 12.2], size: [0.03, 5.2, 0.03] }); S.box(M.rust, { at: [-2.4, 2.6, 12.2], size: [0.03, 5.2, 0.03] });
  // pipes along the floor on brackets, a valve wheel
  S.capsule(M.pipe, { from: [-15, 0.32, 11], to: [-6, 0.32, 11], r: 0.14 });
  S.capsule(M.pipe, { from: [-15, 0.32, 11.5], to: [-9, 0.32, 11.5], r: 0.1 });
  for (let x = -14; x < -6; x += 2) S.box(M.rust, { at: [x, 0.12, 11.2], size: [0.12, 0.24, 0.9] });
  S.torus(M.rust, { at: [-10, 0.62, 11], R: 0.18, r: 0.03, rot: [90, 0, 0] });
  S.capsule(M.rust, { from: [-10, 0.32, 11], to: [-10, 0.62, 11], r: 0.03 });
  S.capsule(M.rust, { from: [-10.18, 0.62, 11], to: [-9.82, 0.62, 11], r: 0.02 }); S.capsule(M.rust, { from: [-10, 0.62, 10.82], to: [-10, 0.62, 11.18], r: 0.02 });
  // crates
  S.box(M.crate, { at: [1.6, 0.4, 8], size: [1.1, 0.8, 0.9], round: 0.02 });
  S.box(M.crate, { at: [1.7, 1.1, 8.1], size: [0.8, 0.6, 0.7], rot: [0, 12, 0], round: 0.02 });
  S.box(M.crate, { at: [2.6, 0.3, 7.5], size: [0.7, 0.6, 0.6], rot: [0, -20, 0], round: 0.02 });

  // the door hut: brick, a steel door, a lamp over it, a keypad
  S.box(M.brick, { at: [5, 1.4, 12], size: [3.6, 2.8, 2.6] });
  S.box(M.concrete, { at: [5, 2.9, 12], size: [3.9, 0.2, 2.9] });
  S.box(M.door, { at: [5.2, 1.05, 10.68], size: [1.0, 2.1, 0.08] });
  S.box(M.amber, { at: [5.2, 2.4, 10.62], size: [0.45, 0.12, 0.16] });
  S.box(M.steel, { at: [5.2, 2.5, 10.62], size: [0.6, 0.05, 0.25] });
  S.box(M.green, { at: [5.95, 1.2, 10.68], size: [0.12, 0.18, 0.04] });
  // the vending machine beside it
  S.box(M.steel, { at: [7.4, 0.95, 11.4], size: [1.0, 1.9, 0.8], round: 0.03 });
  S.box(M.vend, { at: [7.3, 1.25, 10.99], size: [0.72, 1.0, 0.02] });
  S.box(M.amber, { at: [7.3, 0.5, 10.99], size: [0.5, 0.08, 0.02] });
  S.box(M.grille, { at: [7.3, 0.25, 10.98], size: [0.6, 0.2, 0.04] });

  // the big neon sign on its frame, right of frame
  {
    const sx = 10.5, sz = 13.5, sy = 5.8, sw = 3.6, sh = 4.6;
    for (const dx of [-1.2, 1.2]) S.box(M.rust, { at: [sx + dx, sy / 2 - 0.6, sz + 0.2], size: [0.2, sy - 1.2 - sh / 2 + 2.3, 0.2] });
    S.capsule(M.rust, { from: [sx - 1.2, 0.4, sz + 0.2], to: [sx + 1.2, 3.2, sz + 0.2], r: 0.05 }); S.capsule(M.rust, { from: [sx + 1.2, 0.4, sz + 0.2], to: [sx - 1.2, 3.2, sz + 0.2], r: 0.05 });
    S.box(M.signBack, { at: [sx, sy, sz], size: [sw, sh, 0.25] });
    const z = sz - 0.2, x0 = sx - sw / 2 + 0.2, x1 = sx + sw / 2 - 0.2, y0 = sy - sh / 2 + 0.2, y1 = sy + sh / 2 - 0.2;
    for (const [a, b, c, d] of [[x0, y0, x1, y0], [x1, y0, x1, y1], [x1, y1, x0, y1], [x0, y1, x0, y0]]) S.capsule(M.cyan, { from: [a, b, z], to: [c, d, z], r: 0.06 });
    const flick = (f % 60 >= 17 && f % 60 < 20) || f % 60 === 23 || (f >= 120 && f < 124);
    [0, 3, 1].forEach((g, row) => {
      const gx = sx - 1.0, gy = y1 - 0.4 - row * 1.35;
      for (const [a, b, c, d] of GLYPHS[g]) S.capsule(row === 1 && flick ? M.deadTube : M.pink, { from: [gx + a * 0.5, gy - b * 0.25, z], to: [gx + c * 0.5, gy - d * 0.25, z + 0.001], r: 0.07 });
    });
    // its cable down to the parapet
    let prev = [sx - 1.8, sy - 1, sz];
    for (let k = 1; k <= 6; k++) { const u = k / 6, p = [sx - 1.8 - u * 3, sy - 1 - u * (sy - 3.1) + Math.sin(u * Math.PI) * -0.8, sz + u * 2.2]; S.capsule(M.cable, { from: prev, to: p, r: 0.03 }); prev = p; }
  }

  // ---------------------------------------------------------------- the figure under a clear umbrella, facing the city
  {
    const fx = -1.0, fz = 7.5, sway = Math.sin(S.phase(1) * Math.PI * 2) * 2;
    S.box(M.cable, { at: [fx - 0.13, 0.06, fz - 0.05], size: [0.13, 0.12, 0.3], round: 0.03 }); S.box(M.cable, { at: [fx + 0.13, 0.06, fz - 0.05], size: [0.13, 0.12, 0.3], round: 0.03 });
    S.capsule(M.coat, { from: [fx - 0.12, 0.12, fz], to: [fx - 0.11, 0.85, fz], r: 0.08 }); S.capsule(M.coat, { from: [fx + 0.12, 0.12, fz], to: [fx + 0.11, 0.85, fz], r: 0.08 });
    S.cyl(M.coat, { at: [fx, 0.75, fz], r: 0.32, h: 0.5, round: 0.05 });
    S.cyl(M.coat, { at: [fx, 1.2, fz], r: 0.26, h: 0.5, round: 0.08 });
    S.capsule(M.coat, { from: [fx - 0.24, 1.43, fz], to: [fx + 0.24, 1.43, fz], r: 0.1 });
    S.cyl(M.coat, { at: [fx, 1.52, fz], r: 0.1, h: 0.12 });
    S.sphere(M.skin, { at: [fx, 1.66, fz], r: 0.12 });
    S.sphere(M.coat, { at: [fx, 1.7, fz + 0.02], r: 0.125 });   // a hood over the head
    S.capsule(M.coat, { from: [fx - 0.28, 1.4, fz], to: [fx - 0.33, 0.95, fz + 0.05], r: 0.065 });
    S.capsule(M.coat, { from: [fx + 0.28, 1.4, fz], to: [fx + 0.3, 1.2, fz - 0.15], r: 0.065 });
    S.group({ at: [fx + 0.3, 1.2, fz - 0.15], rot: [sway * 0.4, 0, sway] }, () => {
      S.capsule(M.pipe, { from: [0, -0.1, 0], to: [0, 1.15, 0], r: 0.015 });
      S.cyl(M.canopy, { at: [0, 1.12, 0], r: 0.75, h: 0.04, round: 0.02 });
      S.cyl(M.canopy, { at: [0, 1.17, 0], r: 0.55, h: 0.08, round: 0.03 }); S.cyl(M.canopy, { at: [0, 1.24, 0], r: 0.3, h: 0.08, round: 0.03 });   // the dome's rise in tiers
      S.torus(M.cyan, { at: [0, 1.1, 0], R: 0.76, r: 0.018, rot: [90, 0, 0] });
    });
  }

  // ---------------------------------------------------------------- rain: drops falling through the near air
  const rr = rng(7);
  for (let i = 0; i < 90; i++) {
    const x = -10 + rr() * 20, z = 1.5 + rr() * 16, y0 = rr() * 8, cyc = 3 + Math.floor(rr() * 3);
    const y = 8 - ((S.phase(cyc) * 8 + y0) % 8);
    S.capsule(M.rain, { from: [x, y, z], to: [x + 0.03, y + 0.32, z], r: 0.008, floats: 'rain', respawns: 'a drop starts again above the frame' });
  }



}

// a minimum scene that proves the engine: a floor, a crate, a pillar, a pink tube that lights them
export default function build(S) {
  S.frame({ w: 320, h: 180, fps: 30, seconds: 2 });
  S.camera({ pos: [0, 1.6, -5], look: [0, 0.8, 0], fov: 50 });
  S.air({ top: '#0a0614', horizon: '#3a1550', skyAmbient: '#2a2448', groundAmbient: '#141020', fog: '#2a1640', fogDensity: 0.02, fogStart: 6, scatter: 0.01, ambient: 4 });
  const floor = S.material('wet-concrete', { ramp: ['#1c1726', '#2c2438', '#41364f', '#5c4e6c'], pattern: { kind: 'grime', cell: 0.25, amount: 0.6 }, refl: 0.35, spec: 0.4 });
  const crate = S.material('crate-steel', { ramp: ['#2a1e1a', '#4a3226', '#6e4c32', '#9a6c44'], pattern: { kind: 'panels', cell: [0.5, 0.5] }, outline: 0.3 });
  const tube = S.material('pink-tube', { emit: '#ff4ea2', power: 3 });
  S.box(floor, { at: [0, -0.1, 0], size: [20, 0.2, 20] });
  S.group({ at: [0.8, 0.5, 0.5], rot: [0, 360 * S.phase(1), 0] }, () => S.box(crate, { at: [0, 0, 0], size: [1, 1, 1], round: 0.04 }));
  S.cyl(crate, { at: [-1.2, 1, 1.2], r: 0.3, h: 2 });
  S.capsule(tube, { from: [-2, 2.2, 0.2], to: [0.5, 2.2, 0.2], r: 0.04, floats: 'hangs from the ceiling off frame' });
}

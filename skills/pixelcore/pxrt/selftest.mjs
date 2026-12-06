#!/usr/bin/env node
// pxrt selftest: the checks pass a sound scene and catch each planted fault (a detector that never fails proves nothing)
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { checkScene } from './checks.mjs';

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'pxrt-selftest-'));
const base = `
  S.frame({ w: 64, h: 36, fps: 10, seconds: 2 });
  const floor = S.material('wet-concrete', { ramp: ['#1c1726', '#2c2438', '#41364f'] });
  const tube = S.material('pink-tube', { emit: '#ff4ea2', power: 3 });
  S.box(floor, { at: [0, -0.1, 0], size: [10, 0.2, 10] });
  S.cyl(floor, { at: [1, 1, 1], r: 0.3, h: 2 });
  S.capsule(tube, { from: [1, 2, 1], to: [2, 2, 1], r: 0.05 });`;
const cases = [
  ['sound', base, null],
  ['floating', base + `\n  S.box(floor, { at: [0, 3, 0], size: [1, 1, 1] });`, /support/],
  ['random', base + `\n  const j = Math.random();`, /unseeded/],
  ['placeholder name', base + `\n  S.box(S.material('test', { ramp: ['#000', '#444', '#888'] }), { at: [0, 0.5, 0], size: [1, 1, 1] });`, /placeholder name/],
  ['unused material', base + `\n  S.material('rust-steel', { ramp: ['#000', '#444', '#888'] });`, /never used/],
  ['no light', base.replace(`S.capsule(tube`, `S.capsule(floor`).replace(`  const tube = S.material('pink-tube', { emit: '#ff4ea2', power: 3 });`, ''), /nothing emits/],
  ['loop that does not close', base + `\n  S.box(floor, { at: [S.t * 2, 0.5, 0], size: [0.5, 0.5, 0.5] });`, /jumps/],
];
let bad = 0;
for (const [name, body, expect] of cases) {
  const file = path.join(dir, `${name.replace(/\W+/g, '-')}.js`);
  fs.writeFileSync(file, `export default function build(S) {${body}\n}\n`);
  const { fails } = checkScene(file, (await import(`file://${file}`)).default);
  const ok = expect ? fails.some((f) => expect.test(f)) : fails.length === 0;
  if (!ok) bad++;
  console.log(`${ok ? 'ok  ' : 'FAIL'} ${name}${ok ? '' : `: ${fails.join(' | ') || 'no failure reported'}`}`);
}
fs.rmSync(dir, { recursive: true, force: true });
process.exit(bad ? 1 : 0);

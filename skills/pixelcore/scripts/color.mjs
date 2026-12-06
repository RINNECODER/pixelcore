#!/usr/bin/env node
// color — colour mechanism for palette work. It never proposes colours: every input is an argument (references/color.md).
//   node color.mjs ramp --from "L C h" --to "L C h" --steps n [--peak C]   → hex steps; hue goes the short way round
//   node color.mjs measure frame.png                                          → value / temperature / chroma report
import { spawnSync } from 'node:child_process';

export function oklchToRgb(/** @type {number} */ L, /** @type {number} */ C, /** @type {number} */ h) {
  const a = C * Math.cos((h * Math.PI) / 180), b = C * Math.sin((h * Math.PI) / 180);
  const l = (L + 0.3963377774 * a + 0.2158037573 * b) ** 3, m = (L - 0.1055613458 * a - 0.0638541728 * b) ** 3, s = (L - 0.0894841775 * a - 1.291485548 * b) ** 3;
  return [4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s, -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s, -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s]
    .map((c) => { c = Math.max(0, Math.min(1, c)); return c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055; });
}
export function rgbToOklch(/** @type {number[]} */ rgb) {
  const [r, g, b] = rgb.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b), m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b), s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [L, Math.hypot(A, B), ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360];
}
export const hexOf = (/** @type {number[]} */ rgb) => '#' + rgb.map((c) => Math.round(c * 255).toString(16).padStart(2, '0')).join('');
/** a ramp between two OKLCH colours; chroma may bow toward `peak` in the middle */
export function ramp(/** @type {number[]} */ from, /** @type {number[]} */ to, /** @type {number} */ steps, /** @type {number | undefined} */ peak) {
  const dh = ((to[2] - from[2] + 540) % 360) - 180;
  return Array.from({ length: steps }, (_, i) => {
    const t = steps === 1 ? 0 : i / (steps - 1), lin = from[1] + (to[1] - from[1]) * t, C = peak === undefined ? lin : lin + (peak - (from[1] + to[1]) / 2) * 4 * t * (1 - t);
    return hexOf(oklchToRgb(from[0] + (to[0] - from[0]) * t, Math.max(0, C), from[2] + dh * t));
  });
}

/** measurements of an RGB frame; no verdicts */
export function measure(/** @type {Uint8Array} */ rgb, /** @type {number} */ W, /** @type {number} */ H) {
  const n = W * H, lch = new Float32Array(n * 3), colours = new Map();
  for (let i = 0; i < n; i++) {
    const c = rgbToOklch([rgb[i * 3] / 255, rgb[i * 3 + 1] / 255, rgb[i * 3 + 2] / 255]); lch.set(c, i * 3);
    const k = (rgb[i * 3] << 16) | (rgb[i * 3 + 1] << 8) | rgb[i * 3 + 2]; colours.set(k, (colours.get(k) ?? 0) + 1);
  }
  const Ls = Array.from({ length: n }, (_, i) => lch[i * 3]).sort((a, b) => a - b), q = (/** @type {number} */ p) => Ls[Math.floor(p * (n - 1))];
  const lo = q(0.33), hi = q(0.8), warmth = (/** @type {number} */ h, /** @type {number} */ C) => C * Math.cos(((h - 60) * Math.PI) / 180);   // + toward orange, − toward blue
  let wLit = 0, nLit = 0, wSh = 0, nSh = 0;
  const bands = [0, 0, 0, 0, 0].map(() => ({ c: 0, n: 0 })), hues = new Array(12).fill(0);
  for (let i = 0; i < n; i++) {
    const [L, C, h] = [lch[i * 3], lch[i * 3 + 1], lch[i * 3 + 2]];
    if (L >= hi) { wLit += warmth(h, C); nLit++; } else if (L <= lo) { wSh += warmth(h, C); nSh++; }
    const b = bands[Math.min(4, Math.floor(L * 5))]; b.c += C; b.n++;
    if (C > 0.04) hues[Math.floor(h / 30) % 12]++;
  }
  let cmax = 0, top = 0;
  for (let i = 0; i < n; i++) cmax = Math.max(cmax, lch[i * 3 + 1]);
  for (let i = 0; i < n; i++) if (lch[i * 3 + 1] > cmax * 0.8) top++;
  return {
    colours: colours.size, value: { p5: q(0.05), p50: q(0.5), p95: q(0.95) },
    temperature: { lit: nLit ? wLit / nLit : 0, shade: nSh ? wSh / nSh : 0 },
    chromaByValue: bands.map((b) => (b.n ? +(b.c / b.n).toFixed(3) : null)),
    accentShare: top / n,
    hueShare: hues.map((v, k) => [`${k * 30}–${k * 30 + 30}°`, +(v / n).toFixed(3)]).filter(([, v]) => /** @type {number} */ (v) > 0.01),
  };
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const [cmd, ...a] = process.argv.slice(2), opt = (/** @type {string} */ k) => { const i = a.indexOf(k); return i < 0 ? undefined : a[i + 1]; };
  if (cmd === 'ramp') {
    const p = (/** @type {string | undefined} */ s) => (s ?? '').split(/[ ,]+/).map(Number);
    if (!opt('--from') || !opt('--to') || !opt('--steps')) { console.log('usage: color.mjs ramp --from "L C h" --to "L C h" --steps n [--peak C]'); process.exit(2); }
    console.log(ramp(p(opt('--from')), p(opt('--to')), Number(opt('--steps')), opt('--peak') === undefined ? undefined : Number(opt('--peak'))).join(' '));
  } else if (cmd === 'measure' && a[0]) {
    const probe = spawnSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0', '-show_entries', 'stream=width,height', '-of', 'csv=p=0', a[0]], { encoding: 'utf8' });
    const [W, H] = probe.stdout.trim().split(',').map(Number);
    const raw = spawnSync('ffmpeg', ['-v', 'error', '-i', a[0], '-frames:v', '1', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'], { maxBuffer: 1 << 28 }).stdout;
    const r = measure(raw, W, H);
    console.log(`colours ${r.colours}
value (OKLab L) p5 ${r.value.p5.toFixed(2)}  p50 ${r.value.p50.toFixed(2)}  p95 ${r.value.p95.toFixed(2)}
temperature (+ warm, − cool)  lit ${r.temperature.lit.toFixed(3)}  shade ${r.temperature.shade.toFixed(3)}
chroma by value band (dark → light) ${r.chromaByValue.join('  ')}
accent share (px within 80 % of max chroma) ${(r.accentShare * 100).toFixed(1)} %
hue share ${r.hueShare.map(([k, v]) => `${k} ${(/** @type {number} */ (v) * 100).toFixed(1)}%`).join(', ')}`);
  } else { console.log('usage: color.mjs ramp … | measure <png>'); process.exit(2); }
}

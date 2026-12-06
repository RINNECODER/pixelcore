#!/usr/bin/env node
// pxrt/render — check a scene, trace it in headless Chrome (WebGL2), write the files.
//   node render.mjs <scene.js> [--out base] [--still] [--frame n] [--views] [--scale 3] [--no-check]
//   --still: frame n only (PNG) · --views: also the normal, depth, light and unsnapped views of frame n, one sheet
// Writes base.png (frame n, ×scale), and for a loop base.mp4 (×scale) and base.gif (×2). Exits 1 on a failed check.
import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { launch } from '../scripts/harness.mjs';
import { checkScene, checkPixels } from './checks.mjs';

const args = process.argv.slice(2), opt = (/** @type {string} */ k, /** @type {any} */ d) => { const i = args.indexOf(k); return i < 0 ? d : args[i + 1]; };
const file = args.find((a) => a.endsWith('.js') || a.endsWith('.mjs'));
if (!file) { console.log('usage: node render.mjs <scene.js> [--out base] [--still] [--frame n] [--views] [--scale 3] [--no-check]'); process.exit(2); }
const sceneAbs = path.resolve(file), out = path.resolve(opt('--out', sceneAbs.replace(/\.m?js$/, ''))), scale = Number(opt('--scale', 3)), fN = Number(opt('--frame', 0));
const still = args.includes('--still');
fs.mkdirSync(path.dirname(out), { recursive: true });

// 1. scene rules
if (!args.includes('--no-check')) {
  const { fails, notes } = checkScene(sceneAbs, (await import(`file://${sceneAbs}`)).default);
  for (const n of notes) console.log(`note  ${n}`);
  for (const f of fails) console.log(`FAIL  ${f}`);
  if (fails.length) { console.log(`${fails.length} scene check(s) failed: nothing rendered`); process.exit(1); }
}

// 2. serve the engine and the scene's folder
const ENGINE = path.dirname(fileURLToPath(import.meta.url)), SCENE_DIR = path.dirname(sceneAbs);
const server = http.createServer((req, res) => {
  const u = decodeURIComponent((req.url ?? '/').split('?')[0]), [root, rel] = u.startsWith('/scene/') ? [SCENE_DIR, u.slice(7)] : [ENGINE, u.slice(1) || 'index.html'];
  const p = path.resolve(root, rel);
  if (!p.startsWith(root) || !fs.existsSync(p)) { res.writeHead(404); res.end(); return; }
  res.writeHead(200, { 'content-type': /\.m?js$/.test(p) ? 'text/javascript' : 'text/html', 'cache-control': 'no-store' }); res.end(fs.readFileSync(p));
});
await new Promise((r) => server.listen(0, '127.0.0.1', () => r(0)));
const base = `http://127.0.0.1:${/** @type {any} */ (server.address()).port}`;
const page = await launch({ base, autoServe: false, width: 400, height: 300 });
const finish = async (/** @type {number} */ code) => { await page.close(); server.close(); process.exit(code); };
try {
  await page.goto(`${base}/index.html?scene=/scene/${path.basename(sceneAbs)}`);
  const info = await page.eval(`(async () => { for (let i = 0; i < 400 && !window.__pxrt; i++) await new Promise(r => setTimeout(r, 50)); return { error: __pxrt.error, W: __pxrt.W, H: __pxrt.H, fps: __pxrt.fps, frames: __pxrt.frames }; })()`, { timeout: 60000 });
  if (info.error) { console.log(`the page threw: ${info.error}`); await finish(3); }
  const { W, H, fps, frames } = info;
  const grab = async (/** @type {number} */ f, d = 0) => Buffer.from(await page.eval(`__pxrt.render(${f}, ${d})`, { timeout: 120000 }), 'base64');
  const t0 = Date.now(), first = await grab(fN), ms = Date.now() - t0;
  console.log(`frame ${fN}: ${W}×${H} in ${ms} ms; ${JSON.stringify(await page.eval('__pxrt.info()'))}`);
  const pc = checkPixels(first, W, H);
  console.log(`pixels: ${pc.colours} colours, lone px ${(pc.lone * 100).toFixed(2)} % (≤ 1 %)`);
  const ffmpeg = (/** @type {string[]} */ a, /** @type {Buffer[]} */ bufs, w = W, h = H) => new Promise((res, rej) => {
    const p = spawn('ffmpeg', ['-v', 'error', '-y', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', `${w}x${h}`, '-r', String(fps), '-i', '-', ...a], { stdio: ['pipe', 'inherit', 'inherit'] });
    p.on('close', (c) => (c ? rej(new Error(`ffmpeg ${c}`)) : res(0))); for (const b of bufs) p.stdin.write(b); p.stdin.end();
  });
  await ffmpeg(['-frames:v', '1', '-vf', `scale=iw*${scale}:ih*${scale}:flags=neighbor`, `${out}.png`], [first]);
  if (args.includes('--views')) {
    const views = [first, await grab(fN, 3), await grab(fN, 5), await grab(fN, 1), await grab(fN, 2)];
    await ffmpeg(['-frames:v', '1', '-filter_complex', `[0]split=5[a][b][c][d][e];[a]crop=${W}:${H}:0:0[a1];[b]crop=${W}:${H}:0:${H}[b1];[c]crop=${W}:${H}:0:${2 * H}[c1];[d]crop=${W}:${H}:0:${3 * H}[d1];[e]crop=${W}:${H}:0:${4 * H}[e1];[a1][b1][c1][d1][e1]xstack=inputs=5:layout=0_0|w0_0|0_h0|w0_h0|0_h0+h0,scale=iw*2:ih*2:flags=neighbor`, `${out}-views.png`], [Buffer.concat(views)], W, H * 5).catch(async () => {
      // simple fallback: a vertical strip
      await ffmpeg(['-frames:v', '1', '-vf', `scale=iw*2:ih*2:flags=neighbor`, `${out}-views.png`], [Buffer.concat(views)], W, H * 5);
    });
    console.log(`views: final, unsnapped, light only, normals, depth (top → bottom) → ${out}-views.png`);
  }
  if (!still) {
    const all = [];
    let worst = 0, seam = 0, prev = null;
    const diff = (/** @type {Buffer} */ a, /** @type {Buffer} */ b) => { let n = 0; for (let i = 0; i < a.length; i += 3) if (a[i] !== b[i] || a[i + 1] !== b[i + 1] || a[i + 2] !== b[i + 2]) n++; return n; };
    const t1 = Date.now();
    for (let f = 0; f < frames; f++) { const b = f === fN ? first : await grab(f); if (prev) worst = Math.max(worst, diff(prev, b)); all.push(b); prev = b; if (f % 30 === 29) process.stdout.write(`  ${f + 1}/${frames} (${((Date.now() - t1) / (f + 1)).toFixed(0)} ms/frame)\n`); }
    seam = diff(all[frames - 1], all[0]);
    console.log(`loop: ${frames} frames; seam step ${seam} px against the largest step ${worst} px${worst === 0 ? ' — NOTHING MOVES' : ''}`);
    let bad = 0;
    if (worst === 0 && frames > 1) { console.log('FAIL  motion: every frame is the same'); bad++; }
    if (seam > worst * 1.25 + 50) { console.log('FAIL  seam: the loop jumps where it closes'); bad++; }
    await ffmpeg(['-vf', `scale=iw*${scale}:ih*${scale}:flags=neighbor`, '-c:v', 'libx264', '-crf', '12', '-pix_fmt', 'yuv420p', '-movflags', '+faststart', `${out}.mp4`], all);
    await ffmpeg(['-vf', 'scale=iw*2:ih*2:flags=neighbor,split[a][b];[a]palettegen=max_colors=256:stats_mode=full[p];[b][p]paletteuse=dither=none', '-loop', '0', `${out}.gif`], all);
    console.log(`wrote ${out}.png, ${out}.mp4, ${out}.gif`);
    await finish(bad ? 1 : 0);
  }
  console.log(`wrote ${out}.png`);
  await finish(pc.lone > 0.01 ? 1 : 0);
} catch (e) { console.log(String(/** @type {any} */ (e)?.stack ?? e)); await finish(3); }

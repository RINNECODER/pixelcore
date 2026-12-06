// pxrt/gl — the WebGL2 renderer: packs a scene, uploads it as data textures, traces one frame, reads it back.
import { VERT, FRAG } from './shader.js';
import { pack, buildFrame, lin, hex } from './scene.js';

export function createRenderer(/** @type {(S: any) => void} */ build) {
  const probe = buildFrame(build, 0, null).out, W = probe.w, H = probe.h;
  const canvas = new OffscreenCanvas(W, H), gl = /** @type {WebGL2RenderingContext} */ (canvas.getContext('webgl2', { antialias: false, preserveDrawingBuffer: true }));
  if (!gl) throw new Error('pxrt needs WebGL2');
  const sh = (/** @type {number} */ type, /** @type {string} */ src) => { const s = /** @type {WebGLShader} */ (gl.createShader(type)); gl.shaderSource(s, src); gl.compileShader(s); if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error(`shader: ${gl.getShaderInfoLog(s)}`); return s; };
  const prog = /** @type {WebGLProgram} */ (gl.createProgram());
  gl.attachShader(prog, sh(gl.VERTEX_SHADER, VERT)); gl.attachShader(prog, sh(gl.FRAGMENT_SHADER, FRAG)); gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(`link: ${gl.getProgramInfoLog(prog)}`);
  gl.useProgram(prog);
  const buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buf); gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const loc = gl.getAttribLocation(prog, 'aPos'); gl.enableVertexAttribArray(loc); gl.vertexAttribPointer(loc, 2, gl.FLOAT, false, 0, 0);
  const U = (/** @type {string} */ n) => gl.getUniformLocation(prog, n);
  const texNames = ['uPrims', 'uMats', 'uLights', 'uGrid', 'uList', 'uPoly', 'uPal'], texs = texNames.map(() => gl.createTexture());
  texNames.forEach((n, i) => gl.uniform1i(U(n), i));
  const upload = (/** @type {number} */ i, /** @type {Float32Array | Uint8Array} */ data, /** @type {number} */ w) => {
    gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, texs[i]);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST); gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    const f = data instanceof Float32Array, h = data.length / 4 / w;
    gl.texImage2D(gl.TEXTURE_2D, 0, f ? gl.RGBA32F : gl.RGBA8, w, h, 0, gl.RGBA, f ? gl.FLOAT : gl.UNSIGNED_BYTE, data);
  };
  const v3 = (/** @type {string} */ n, /** @type {number[]} */ v) => gl.uniform3f(U(n), v[0], v[1], v[2]);
  const linC = (/** @type {string} */ s) => hex(s).map(lin);
  const norm = (/** @type {number[]} */ v) => { const l = Math.hypot(...v); return v.map((x) => x / l); };
  const cross = (/** @type {number[]} */ a, /** @type {number[]} */ b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  let last = /** @type {any} */ (null);
  return {
    W, H, fps: probe.fps, seconds: probe.seconds, frames: Math.round(probe.fps * probe.seconds),
    /** @returns {Uint8Array} RGB, top row first */
    render(/** @type {number} */ f, debug = 0) {
      const S = buildFrame(build, f, probe), P = pack(S); last = { S, P };
      upload(0, P.prims, P.texW); upload(1, P.mats, P.texW); upload(2, P.lights, P.texW); upload(3, P.gridTex, P.texW); upload(4, P.list, P.texW); upload(5, P.poly, P.texW); upload(6, P.pal, P.palW);
      const c = S.cam, F = norm(c.look.map((/** @type {number} */ v, /** @type {number} */ i) => v - c.pos[i])), R = norm(cross([0, 1, 0], F)), Up = cross(F, R);
      v3('uCamPos', c.pos); v3('uCamF', F); v3('uCamR', R); v3('uCamU', Up); gl.uniform1f(U('uTanHalf'), Math.tan((c.fov * Math.PI) / 360));
      gl.uniform2f(U('uRes'), W, H); gl.uniform1f(U('uTime'), S.t);
      gl.uniform1i(U('uNumLights'), P.numLights); gl.uniform1i(U('uPalW'), P.palW);
      v3('uGridMin', P.gridMin); v3('uGridMax', P.gridMax); gl.uniform2i(U('uGridN'), P.gridN[0], P.gridN[1]);
      const e = S.env;
      v3('uSkyTop', linC(e.top)); v3('uSkyHor', linC(e.horizon)); v3('uSkyAmb', linC(e.skyAmbient)); v3('uGroundAmb', linC(e.groundAmbient)); v3('uFog', linC(e.fog));
      gl.uniform1f(U('uFogDensity'), e.fogDensity); gl.uniform1f(U('uFogStart'), e.fogStart); gl.uniform1f(U('uAmbient'), e.ambient); gl.uniform1f(U('uScatter'), e.scatter); gl.uniform1f(U('uExposure'), e.exposure ?? 1);
      gl.uniform1f(U('uCloud'), e.cloud); v3('uCloudLit', linC(e.cloudLit)); v3('uCloudDark', linC(e.cloudDark));
      gl.uniform1i(U('uSkyRow'), P.skyRow); gl.uniform1i(U('uDebug'), debug); gl.uniform1i(U('uMaxSteps'), e.maxSteps ?? 220);
      gl.uniform1f(U('uFar'), e.far ?? 400); gl.uniform1f(U('uDither'), e.dither ?? 0);
      gl.viewport(0, 0, W, H); gl.drawArrays(gl.TRIANGLES, 0, 3);
      const px = new Uint8Array(W * H * 4); gl.readPixels(0, 0, W, H, gl.RGBA, gl.UNSIGNED_BYTE, px);
      const out = new Uint8Array(W * H * 3);
      for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) { const s = ((H - 1 - y) * W + x) * 4, d = (y * W + x) * 3; out[d] = px[s]; out[d + 1] = px[s + 1]; out[d + 2] = px[s + 2]; }
      return out;
    },
    info() {
      const { S, P } = last;
      return { prims: S.prims.length, mats: S.mats.length, lights: P.numLights, busiest: P.busiest, grid: P.gridN, palRows: P.palRows,
        palette: new Set(Array.from({ length: P.pal.length / 4 }, (_, i) => P.pal[i * 4 + 3] ? (P.pal[i * 4] << 16) | (P.pal[i * 4 + 1] << 8) | P.pal[i * 4 + 2] : -1)).size - 1 };
    },
  };
}

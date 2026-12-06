# pxrt — traced pixel art

pxrt renders a scene of real 3D geometry with ray-traced light and snaps every pixel to its material's palette row.
Use it when light, depth and shadow must be **consistent everywhere**: the 2D engine paints light per layer and fakes
surface directions, so a hand-placed lamp and a hand-shaded hub disagree. In pxrt they cannot, because nothing is
hand-shaded.

```sh
node pxrt/checks.mjs my-scene.js                       # the scene rules alone (1 s)
node pxrt/render.mjs my-scene.js --still --views       # frame 0 + a sheet: final, unsnapped, light only, normals, depth
node pxrt/render.mjs my-scene.js                       # the loop: .png, .mp4 (×3), .gif (×2); fails on a jump or a still loop
```

## What the engine guarantees, and how

| guarantee | mechanism |
|---|---|
| every surface direction is true | normals come from the signed distance of the shape (box, cylinder, sphere, capsule, prism, torus, gear) |
| every light has a source | there is no `addLight`: a material with `emit` + `power` IS a light; its geometry is sampled into light points |
| shadows, contact and occlusion agree with the geometry | soft shadow rays and ambient occlusion are marched through the same distance field |
| glow sits around its emitter | in-scatter of each light along the view ray (`scatter`), stepped by the palette snap |
| reflections show what is really there | one mirror bounce on `refl` materials (wet roof, puddles, glass, car paint) |
| depth reads | perspective camera + fog by distance; far things lose contrast by the air, not by a painted value |
| colours stay pixel art | each material has a palette row: its ramp × the irradiance states the scene's lights can make; a pixel takes the nearest entry (OKLab) |
| the loop closes | `S.phase(cycles)` refuses non-whole cycles; the checks compare every part frame to frame, the seam included |

## The rules an AI must follow (the checks enforce them)

1. **Declare, never paint.** A scene module exports `build(S)`; it places primitives with materials. No colour on a
   primitive, no shade, no light without geometry. Banned in source (a check fails): `Math.random`, `Date.now`,
   `addLight`, painted shade, `TODO`/`FIXME`, placeholder names (`test`, `tmp`, `default`, `box`, `mat1`, `foo`, `lorem`).
2. **Name materials for what they are** (`wet-roof-tar`, `sodium-window`, `umbrella-canopy`); a ramp is the surface
   in white light, dark → light, 3–5 steps. Darkness comes from the light, not from a dark ramp. Every defined material
   must be used.
3. **Everything rests on something.** The support check unions touching parts down to the ground. A part that hangs in
   the air says why: `floats: 'a hover car'`. A part fixed to something off frame: `anchor: 'why'`. Fix a gap with a
   bracket, a leg, a cable; never by silencing it.
4. **Motion is a pure function of `S.t`.** Use `S.phase(cycles)` (whole cycles per loop). A part that teleports in view
   fails; a particle that starts over says so: `respawns: 'a drop starts again above the frame'`. Never add or remove
   parts between frames: switch a material instead (a flickering tube: `pink-neon` ↔ `unlit-tube-glass`).
5. **Light by sources, sized in the world.** `power` of a glowing part is its whole output at 1 m. A lamp lights its
   pool and the wall behind it; check the `light only` view: its structure must read on its own. Raise `exposure`
   (whole frame) before inflating powers.
6. **Detail is geometry and pattern, not noise.** Windows, courses, panels, grime and stripes are laid in the surface's
   own coordinates, seeded per primitive so no two towers repeat. Add parts (ledges, brackets, hoops, cables, vents)
   where the eye goes; leave calm areas calm.
7. **Look at the views before polishing.** `--views` writes final / unsnapped / light only / normals / depth. Wrong
   normals or a light with no visible effect are fixed in the scene, never in the palette.

## Scene API

```js
export default function build(S) {
  S.frame({ w: 640, h: 360, fps: 30, seconds: 6 });
  S.camera({ pos: [0, 1.65, -1.5], look: [0, 9, 60], fov: 52 });
  S.air({ exposure: 5, top: '#07040f', horizon: '#4a1a5a', skyAmbient: '#7a6ab0', groundAmbient: '#4a3a60', ambient: 0.4,
          fog: '#3a1a4a', fogDensity: 0.006, fogStart: 25, scatter: 0.0006, cloud: 0.55, cloudLit: '#8a3068', cloudDark: '#1c0f30' });
  const tar = S.material('wet-roof-tar', { ramp: ['#2c2834', '#3e3848', '#524a5e', '#6a6076'], pattern: { kind: 'grime', cell: 0.7, amount: 0.35 }, refl: 0.12 });
  const tube = S.material('pink-neon', { emit: '#ff3d9a', power: 5 });
  const tower = S.material('tower-grid-sodium', { ramp: [...], pattern: { kind: 'windows', cell: [2.2, 3.4], lit: 0.3, blink: 0.25, emit: '#ffb35a', power: 0.0012 } });
  S.box(tar, { at: [0, -0.15, 5], size: [40, 0.3, 22] });
  S.group({ at: [x, y, z], rot: [0, 360 * S.phase(1), 0] }, () => { /* parts turn together */ });
  S.capsule(tube, { from: [..], to: [..], r: 0.07 });
}
```

Primitives: `box {at,size,rot,round}`, `cyl {at,r,h,rot,round}`, `sphere {at,r}`, `capsule {from,to,r}`,
`prism {at,pts,depth,rot}` (any 2D outline, extruded), `torus {at,R,r,rot}`, `gear {at,R,depth,teeth,tooth,rot}`.
Patterns: `windows {cell,lit,blink,emit,power}`, `courses {cell}`, `panels {cell}`, `grime {cell,amount}`, `stripes {width}`.
Material light response: `spec`, `rough`, `refl`, `outline` (a darker rim where a surface meets something far behind).

Worked example: `pxrt/examples/rooftop.js` (≈880 parts, 38 materials, 240 light samples, 1.3 s a frame at 640×360 on
an M-series GPU). Minimum example: `pxrt/examples/smoke.js`.

## Limits (and the route around each)

- Transparent surfaces are not traced: build a glass canopy as a thin reflective part; a hologram is an emitter.
- At most 48 parts per grid cell: the packer picks a finer grid up to 384²; past that, merge tiny parts.
- 240 light samples per frame: the weakest neighbours are merged first, so a faint far emitter may stop lighting
  (the checks name it). Raise its power or accept it as a glow only.

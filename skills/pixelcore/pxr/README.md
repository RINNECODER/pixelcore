# pxr: hand-pixeled 16-bit scenes with computed light (Rust)

Flat 2D shapes drawn as pixel clusters, with light, shadow, air and reflection calculated per pixel. Every pixel keeps
its material, object, layer, surface direction and depth. Light from every emissive pixel and from the sky is traced
through that depth. There is no 3D render and no filter after the fact.

```sh
cargo run --release --example rooftop -- --out ~/work/rooftop [--still] [--scale 4]
```

This writes `<out>.png` and, when the scene has layers, one transparent `<out>.layer-N-name.png` per layer. Unless
`--still`, it also writes `<out>.gif` (exact palette) and `<out>.mp4`. `--scale n` (default 4) is a whole-number
upscale for every file. The run prints the checks and exits 1 on any FAIL. The rooftop renders 144 frames at
384×216 in about 1.2 s (8.5 ms per frame on 18 threads, every light traced).

## Rules for the AI writing a scene

1. **The engine chooses no colour.** Every ramp, light colour, haze colour, ambient level and tint is the scene's
   decision. Decide each with `references/color.md`, write the reasons at the top of the scene, and measure with
   `node ../scripts/color.mjs measure <out>.png`. Decide again for every scene; never copy a palette.
2. **Detail and variety are design decisions.** `references/detail.md` is the guide: what a surface is made of, how many
   different things a frame holds, where the eye rests. The engine gives mechanism (textures, sprites, text, layers);
   the scene decides what to use and how much.
3. **Name things for what they are.** Materials named `test`, `tmp`, `placeholder`, `default`, `foo` or `mat` are refused.
4. **Light comes from things in the frame.** A glow is an emissive material on a shape the viewer can see. Never paint
   a highlight or a shade: give the surface a direction (`Form`, `extrude`, a sprite's relief) and let the lights shade it.
5. **Things touch.** Every object touches another lit object or the frame edge, or carries `.floats("why")`.
6. **People are jointed figures**, drawn with `Frame::body`. A figure the brief wants drawn another way is
   `Obj::stylised("why")`.
7. **Clusters, not speckle.** Fewer than 1 % lone px (lights, rain and fixed marks are not counted).
8. **Loops close.** Drive every motion with `pxr::phase(t, seconds, cycles)`; the check renders t = one loop and
   requires it to match frame 0 exactly.
9. **Seeded layout.** Use `pxr::Rng` and `pxr::noise`, never time or system randomness.

## The model

- **Depth.**
  - Each pixel's depth comes from its object: a floor (`Obj::floor()`) recedes row by row along `Look::floor`.
  - Anything with a `ground` row takes the floor's depth there; other objects use `plane × plane_depth`.
  - An extruded side lies deeper than its front, and a sprite cell can stand out by its own `depth`.
- **Light.**
  - Emissive pixels become light samples, one per `spacing` px, so long tubes light along their length and cast soft
    shadows.
  - Each sample's shadow is a ray marched across the screen through the depth buffer. A pixel blocks it when the
    ray's depth there falls inside that object's slab (its depth back to its extrusion).
  - The sky light (`sky_dir`, `ambient`) is traced the same way out to `sky_reach`, and loses more under and beside
    nearer things (contact).
  - Silhouette edges turn outward (`rim`), so lights behind and beside draw rims.
- **Colour.**
  - Light value becomes one ramp step per flat area; only the border between two steps is dithered, in 2 px cells.
  - The two light colours giving most of a pixel's light mix in `mix_steps` steps (halves by default), so a surface
    between the pink sign and the cyan koi takes both.
  - Haze (`Look::haze`) moves far things toward the air's colour in a few levels, `near` darkens the nearest, and
    the result is a continuous colour per pixel.
- **Reflection.** An upward face with `reflect` (material) or `Px::Gloss` (a puddle) mirrors what stands above its
  mirror line: an object's own ground row, or the surface's top edge. It ripples by `ripple`.
- **Palette.** After the loop renders, one palette (≤ 256) is fitted to frames spread through it (k-means in OKLab,
  seeded so rare accents survive). Every frame maps to it, then lone pixels merge into their neighbours.
- **Consistency across frames.**
  - Light samples sit on each emitter's own grid, so a moving light glides instead of jumping between grid cells.
  - Every sample is traced (`max_lights` 256), so no per-frame merging reshuffles the light.
  - A colour that pops in for 1–2 frames on a surface the same object holds throughout is settled back.
  - The run prints changes per pixel over the loop by object and writes `<out>.changes.png` (black never changes).
    Read it after every scene: a still thing near the top of the list is a bug in the scene or the engine.

## API

- `Setup`, built once per scene:
  - `light(colour) -> family`
  - `material(name, &ramp, MatOpts { shine, reflect, outline, unlit, emit, texture })`
  - `finish(tint)`
- Colour: `oklch`, `ramp(from_lch, to_lch, steps, peak_chroma)`, `mix`, `hex`.
- `Frame`, built per frame:
  - Objects: `obj(Obj::new(name, mat, plane).ground(y).floor().layer(l).floats(why).no_cast().stylised(why))`.
  - Shapes: `rect`, `ellipse`, `poly`, `line`, `capsule` and `rounded_poly` (round across), and `block` (a box).
  - `extrude(id, d)` gives everything the object holds a depth: its silhouette sweeps toward `look.vanish` into side
    faces and tops with true directions and depths.
  - `pattern(id, |x, y, u, v| Px::Step(n) | Px::Mat(m, step) | Px::Gloss(pct) | Px::Keep)`.
  - Textures: `MatOpts::texture: &[Texture::Grain | Streaks | Patches | Courses]`, laid in the object's own u, v.
    `pxr::noise(x, y, size, seed)` gives smooth noise for patterns.
  - `text(id, x, y, "24H", scale, vertical, form)` writes in a 3×5 pixel font (A–Z, 0–9, `- + . : ! ? / * # =`).
- **Sprites, as in-engine values.**
  - `Sprite` is a grid of `Cell { mat, step, normal, depth, gloss }` per animation frame.
  - Build one in code (`Sprite::build(w, h, frames, relief, |x, y, frame| Option<Cell>)`) or write it in ASCII
    (`Sprite::ascii(&[rows…], legend, relief)`). `Relief::Round` derives directions from the silhouette.
  - `remap` makes material variants.
  - `Frame::sprite(base, &sprite, frame, x, y, flip)` draws it. No light is stored in a sprite: drawn, each cell is
    lit, shadowed, tinted, hazed and reflected like any pixel, and its depth enters the depth buffer.
- **Layers.**
  - `Frame::layer(name, parallax) -> id`; `Obj::layer(id)` puts an object on it.
  - A layer moves by `-look.camera × parallax`, so a swaying or panning camera reads as depth.
  - Each layer is written as its own transparent PNG of frame 0.
- People: `body(Obj, x, ground, &Build, &Outfit, Facing, &Pose) -> Joints`.
  - `Build { height, heads, shoulders, hips, girth }` sets proportions.
  - `Outfit { skin, hair, top, bottom, shoes, skirt, head: Hair | Hood | Bare }` takes scene materials.
  - `Facing::{Front, Back, Left, Right}`.
  - `Pose { thigh, knee, upper, elbow, bob, sway }`, with `Pose::stand()` and `Pose::walk(phase, stride)`.
- `Look`: `ambient, ambient_family, sky_dir, sky_reach, contact, contact_reach, vanish, focal, plane_depth, floor,
  soft, max_lights, mix_steps, rim, haze: Haze { colour, from, to, max, levels }, near, ripple, ripple_phase, camera`.
  Every field is a scene decision.

Debug a pixel: `PXR_PROBE=x,y cargo run --release --example rooftop -- --still` prints which object holds it, its
plane and its normal.

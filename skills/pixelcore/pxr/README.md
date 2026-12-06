# pxr: hand-pixeled 16-bit scenes with computed light (Rust)

Flat 2D shapes drawn as pixel clusters, a small indexed palette, and light that is calculated: each pixel knows its
material, depth plane, object and surface direction, and only emissive materials and the scene's ambient sky light it.
There is no 3D render and no snapping after the fact, so it never looks like a filtered 3D frame.

```sh
cargo run --release --example rooftop -- --out ~/work/rooftop [--still] [--scale 4]
```

This writes `<out>.png`, and unless `--still`, `<out>.gif` (exact palette) and `<out>.mp4`. Then it prints the checks and
exits 1 on any FAIL. `--scale n` (default 4) is a whole-number upscale for all three files. The rooftop example renders 144 frames at 384×216 in about 0.4 s (2.7 ms per frame on 18 threads).

## Rules for the AI writing a scene

1. **The engine chooses no colour.** Every ramp, light colour, ambient level and tint is the scene's decision. Make each
   one with `references/color.md` (value first, light colour vs shade colour, local colour, harmony, accent rarity, air),
   write the reasons in a comment at the top of the scene, and measure the frame with
   `node ../scripts/color.mjs measure <out>.png`. Never copy a palette from another scene: decide again for this one.
2. **Name things for what they are.** Materials named `test`, `tmp`, `placeholder`, `default`, `foo` or `mat` are refused.
3. **Light comes from things in the frame.** A glow is an emissive material (`MatOpts { emit: Some(Emit{..}) }`) on a shape
   the viewer can see. Never paint a highlight or a shade: give the surface a `Form` and let the lights shade it.
4. **Things touch.** Every object must touch another lit object or the frame edge, or carry `.floats("why")`. An object
   that continues behind something or off frame counts as held.
5. **Clusters, not speckle.** Fewer than 1 % lone px (rain and other particles are not counted). Dither cells are 2 px wide.
6. **Loops close.** Drive every motion with `pxr::phase(t, seconds, cycles)`. The check renders t = one loop and requires
   it to match frame 0 exactly.
7. **Seeded layout.** Use `pxr::Rng`, never time or system randomness.
8. **People are jointed figures.** Draw every person with `Frame::body`, which builds them from a skeleton with tapered
   limbs, knees and elbows, a shaped torso, neck, head, hands, feet and clothes. A figure the brief wants drawn another
   way (blocky, a pictogram, a chibi) is allowed: mark it `Obj::stylised("why")`. Objects named as people (figure,
   person, man, woman, kid, guard and so on) without either fail the check.

## API

- `Setup`, built once per scene:
  - `light(colour) -> family`
  - `material(name, &ramp, MatOpts) -> MatId`
  - `finish(tint)` derives each lit ramp per light family and fits the palette into 256 colours.
- Colour: `oklch(l, c, h)`, `ramp(from_lch, to_lch, steps, peak_chroma)`, `mix`, `hex`.
- `Frame`, built per frame by the closure passed to `run`:
  - `obj(Obj::new(name, mat, plane).ground(y).floats(why).no_cast()) -> id`
  - Shapes: `rect`, `ellipse`, `poly`, `line`, and `block` (a front face, extruded).
  - `extrude(id, d)` gives everything the object holds a depth: its silhouette sweeps toward `look.vanish`, and the swept
    px become side faces or tops/undersides with their true directions. A box left of the vanishing point shows its right
    side; one below it shows its top. Call it after the shapes, before the pattern.
  - Each shape takes a `Form` (`FRONT`, `TOP`, `RIGHT`, `LEFT`, `UNDER`, `Sphere`, `CylV`, `CylH`), which gives its true
    surface direction.
  - `pattern(id, |x, y, u, v| Px::Step(n) | Px::Mat(m, step) | Px::Keep)` lays texture in the object's own `u, v`.
  - `look: Look { ambient, ambient_family, sky_dir, contact, contact_reach, vanish, focal, plane_depth, soft,
    tint_share, max_lights, floor_squash }`. These are scene decisions, chosen by the scene too. `sky_dir` is where the
    sky light comes from (z < 0 behind the scene, so shadows fall toward the viewer). Faces turned to it take more light,
    so a front, a side and a top read as three values.
- People: `body(Obj, x, ground, &Build, &Outfit, Facing, &Pose) -> Joints`.
  - `Build { height, heads, shoulders, hips, girth }` sets proportions; `heads` is the height in head heights.
  - `Outfit { skin, hair, top, bottom, shoes, skirt, head: Hair | Hood | Bare }` takes scene materials; `skirt` is a
    coat or dress length in leg lengths.
  - `Facing::{Front, Back, Left, Right}`.
  - `Pose { thigh, knee, upper, elbow, bob, sway }` takes angles in degrees; `Pose::stand()` and
    `Pose::walk(phase, stride)` are starting points.
  - `Joints` returns the hands, the head and the crown, to attach props.
  - `capsule` and `rounded_poly` are the round-normal shapes it is built from; use them for limbs, pipes and tails.
- Light model:
  - Emitters are sampled every `spacing` px. Falloff is a softened inverse square that reaches zero at `reach`.
  - Shadows, all 2D shapes:
    - each light casts across planes (a plane-crossing test); a light on the same plane marches along it.
    - grounded objects throw solid drop shadows onto the floor, from each light and from the sky (`sky_dir`).
    - contact shadow: sky light is lost under and beside nearer things, and under a slab on the same plane.
  - A fold between two faces of one object gets a one-step bevel on the face turned to the sky.
  - Light value becomes one ramp step per flat area; only the border between two steps is dithered (2 px cells).
  - A surface takes the dominant light's tint, glow rings surround emitters, and silhouette edges catch rim light.
  - Then come a selective outline and a lone-pixel cleanup.

Debug a pixel: `PXR_PROBE=x,y cargo run --release --example rooftop -- --still` prints which object holds it, its plane and its normal.

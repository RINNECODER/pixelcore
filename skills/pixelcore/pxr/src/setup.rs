//! A scene's fixed decisions: its materials and light colours. Every colour comes from the scene; the engine only
//! derives what light, air and depth do to them. The palette (≤ `max_colours`) is fitted to the rendered loop once,
//! so it never changes mid-loop.
use crate::color::Rgb;
use crate::detail::Texture;

pub type MatId = u16;

#[derive(Clone, Copy, Default)]
pub struct Emit {
    /// the light colour (from `Setup::light`) this emitter gives off
    pub family: usize,
    /// output at its brightest, in "ramp steps at 1 px" (1–3 lights a wall near it; more reaches across the frame)
    pub power: f32,
    /// how far its light travels, px
    pub reach: f32,
    /// glow rings around the shape, px (0–3)
    pub glow: u8,
    /// one light sample per `spacing` px of the shape (long tubes light along their length, and soften shadows)
    pub spacing: u16,
}

#[derive(Clone, Copy, Default)]
pub struct MatOpts {
    /// specular response 0–1 (wet, metal, glass)
    pub shine: f32,
    /// mirror share 0–1 of an upward face: it shows what stands above it (wet roofs, puddles, polished floors)
    pub reflect: f32,
    /// a darker rim where this material meets something farther (selective outline)
    pub outline: bool,
    /// not lit: its step comes from the pattern alone (a sky gradient, a painted backdrop)
    pub unlit: bool,
    /// a glowing material: its pixels are lights
    pub emit: Option<Emit>,
    /// surface texture laid in the object's own u, v (see `detail::Texture`); the scene picks which and how much
    pub texture: &'static [Texture],
}

pub struct Mat {
    pub name: &'static str,
    pub opts: MatOpts,
    /// the ramp, dark → light, as the surface looks in neutral light
    pub cols: Vec<Rgb>,
}

pub struct Setup {
    pub mats: Vec<Mat>,
    /// light colours
    pub families: Vec<Rgb>,
    /// how strongly a light's colour bends the surfaces it lights, 0–1
    pub tint: f32,
    /// the palette's size: fitted to the loop's colours after rendering
    pub max_colours: usize,
    finished: bool,
}

impl Default for Setup { fn default() -> Self { Self::new() } }

impl Setup {
    pub fn new() -> Self { Setup { mats: vec![], families: vec![], tint: 0.5, max_colours: 256, finished: false } }
    /// a light colour; returns its family index (emitters and the ambient name one)
    pub fn light(&mut self, c: Rgb) -> usize { self.families.push(c); self.families.len() - 1 }
    /// a material: its ramp dark → light, as the surface looks in neutral light
    pub fn material(&mut self, name: &'static str, ramp: &[Rgb], opts: MatOpts) -> MatId {
        assert!(!self.finished, "materials are declared before finish()");
        assert!(ramp.len() >= 2 || opts.unlit, "material {name}: a ramp needs 2+ steps");
        assert!(!["test", "tmp", "placeholder", "default", "foo", "mat"].contains(&name), "material {name}: name it for what it is");
        self.mats.push(Mat { name, opts, cols: ramp.to_vec() });
        (self.mats.len() - 1) as MatId
    }
    /// close the material list. `tint` (0–1): how strongly a light's colour bends the surfaces it lights
    pub fn finish(&mut self, tint: f32) { self.tint = tint; self.finished = true; }
    pub fn mat(&self, id: MatId) -> &Mat { &self.mats[id as usize] }
}

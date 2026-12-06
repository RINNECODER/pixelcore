//! A scene's fixed decisions: its palette, materials and light families. Built once, shared by every frame, so the
//! palette never changes mid-loop. Every colour comes from the scene; this module only derives what light does to it.
use crate::color::{self, Lab, Rgb};

pub type MatId = u16;

#[derive(Clone, Copy, Default)]
pub struct Emit {
    /// the light family (from `Setup::light`) this emitter belongs to
    pub family: usize,
    /// output at its brightest, in "ramp steps at 1 px" (1–3 lights a wall near it; more reaches across the frame)
    pub power: f32,
    /// how far its light travels, px
    pub reach: f32,
    /// glow rings around the shape, px (0–3)
    pub glow: u8,
    /// one light sample per `spacing` px of the shape (long tubes light along their length)
    pub spacing: u16,
}

#[derive(Clone, Copy, Default)]
pub struct MatOpts {
    /// specular response 0–1 (wet, metal, glass)
    pub shine: f32,
    /// a darker rim where this material meets something farther (selective outline)
    pub outline: bool,
    /// not lit: its step comes from the pattern alone (a sky gradient, a painted backdrop)
    pub unlit: bool,
    /// a glowing material: its pixels are lights
    pub emit: Option<Emit>,
}

pub struct Mat {
    pub name: &'static str,
    pub ramp: Vec<u8>,
    /// per light family: the ramp as that light colours it (built by `finish`)
    pub tint: Vec<Vec<u8>>,
    pub opts: MatOpts,
    cols: Vec<Rgb>,
}

pub struct Setup {
    pub pal: Vec<Rgb>,
    pub lab: Vec<Lab>,
    pub mats: Vec<Mat>,
    pub families: Vec<Rgb>,
    finished: bool,
}

impl Default for Setup { fn default() -> Self { Self::new() } }

impl Setup {
    pub fn new() -> Self { Setup { pal: vec![], lab: vec![], mats: vec![], families: vec![], finished: false } }
    /// a light colour; returns its family index (emitters and the ambient name one)
    pub fn light(&mut self, c: Rgb) -> usize { self.families.push(c); self.families.len() - 1 }
    /// a material: its ramp dark → light, as the surface looks in neutral light
    pub fn material(&mut self, name: &'static str, ramp: &[Rgb], opts: MatOpts) -> MatId {
        assert!(!self.finished, "materials are declared before finish()");
        assert!(ramp.len() >= 2 || opts.unlit, "material {name}: a ramp needs 2+ steps");
        assert!(!["test", "tmp", "placeholder", "default", "foo", "mat"].contains(&name), "material {name}: name it for what it is");
        self.mats.push(Mat { name, ramp: vec![], tint: vec![], opts, cols: ramp.to_vec() });
        (self.mats.len() - 1) as MatId
    }
    fn add(&mut self, c: Rgb) -> u8 {
        if let Some(i) = self.pal.iter().position(|p| *p == c) { return i as u8; }
        self.pal.push(c);
        self.lab.push(color::lab(c));
        (self.pal.len() - 1).min(255) as u8
    }
    /// derive every tinted ramp, then fit the palette into 256 colours by merging the closest pairs.
    /// `tint` (0–1): how strongly a light's colour bends the surfaces it lights — a scene decision.
    pub fn finish(&mut self, tint: f32) {
        let fams = self.families.clone();
        let mut all: Vec<(usize, Option<usize>, Vec<Rgb>)> = vec![];
        for (mi, m) in self.mats.iter().enumerate() {
            all.push((mi, None, m.cols.clone()));
            if m.opts.unlit || m.opts.emit.is_some() { continue; }
            for (fi, f) in fams.iter().enumerate() {
                // the surface under that light: its own colour multiplied by the light's, kept at the same value, then mixed
                let fl = [color::to_lin(f[0]), color::to_lin(f[1]), color::to_lin(f[2])];
                let fmax = fl[0].max(fl[1]).max(fl[2]).max(1e-4);
                let lit: Vec<Rgb> = m.cols.iter().map(|c| {
                    let cl = [color::to_lin(c[0]) * fl[0] / fmax, color::to_lin(c[1]) * fl[1] / fmax, color::to_lin(c[2]) * fl[2] / fmax];
                    let mut l = color::lin_to_lab(cl[0], cl[1], cl[2]);
                    l[0] = color::lab(*c)[0];
                    color::mix(*c, color::rgb(l), tint)
                }).collect();
                all.push((mi, Some(fi), lit));
            }
        }
        // a working palette of every distinct colour, merged down to 256
        let mut cols: Vec<Rgb> = vec![];
        for (_, _, r) in &all { for c in r { if !cols.contains(c) { cols.push(*c); } } }
        let mut labs: Vec<Lab> = cols.iter().map(|c| color::lab(*c)).collect();
        let mut remap: Vec<usize> = (0..cols.len()).collect();
        let mut alive: Vec<bool> = vec![true; cols.len()];
        let mut n = cols.len();
        while n > 256 {
            let (mut bi, mut bj, mut bd) = (0, 0, f32::MAX);
            for i in 0..cols.len() { if !alive[i] { continue; } for j in i + 1..cols.len() { if alive[j] { let d = color::dist(labs[i], labs[j]); if d < bd { bd = d; bi = i; bj = j; } } } }
            let m = [(labs[bi][0] + labs[bj][0]) / 2.0, (labs[bi][1] + labs[bj][1]) / 2.0, (labs[bi][2] + labs[bj][2]) / 2.0];
            labs[bi] = m; cols[bi] = color::rgb(m); alive[bj] = false;
            for r in remap.iter_mut() { if *r == bj { *r = bi; } }
            n -= 1;
        }
        let find = |c: &Rgb, cols0: &[Rgb]| cols0.iter().position(|x| x == c).unwrap();
        let cols0 = { let mut v: Vec<Rgb> = vec![]; for (_, _, r) in &all { for c in r { if !v.contains(c) { v.push(*c); } } } v };
        let finals: Vec<Rgb> = (0..cols.len()).map(|i| cols[remap[i]]).collect();
        for (mi, fam, r) in all {
            let idx: Vec<u8> = r.iter().map(|c| self.add(finals[find(c, &cols0)])).collect();
            match fam { None => self.mats[mi].ramp = idx, Some(_) => self.mats[mi].tint.push(idx) }
        }
        assert!(self.pal.len() <= 256, "palette {} colours", self.pal.len());
        self.finished = true;
    }
    pub fn mat(&self, id: MatId) -> &Mat { &self.mats[id as usize] }
}

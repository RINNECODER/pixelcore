//! One frame: draw objects as pixel clusters with a true surface direction per pixel, then light, glow, outline and
//! clean them in palette-index space. Light comes only from emissive materials (and the scene's ambient sky).
use crate::setup::{MatId, Setup};
use rayon::prelude::*;

pub const NONE: u16 = u16::MAX;
const BAYER: [f32; 16] = [0.0, 8.0, 2.0, 10.0, 12.0, 4.0, 14.0, 6.0, 3.0, 11.0, 1.0, 9.0, 15.0, 7.0, 13.0, 5.0];
#[inline]
/// ordered dither threshold; cells are 2 px wide so every dither mark is a 2 px cluster, never a lone px
pub fn bayer(x: usize, y: usize) -> f32 { (BAYER[(y & 3) * 4 + ((x >> 1) & 3)] + 0.5) / 16.0 }

/// which way a pixel faces: x right, y up, z toward the viewer
#[derive(Clone, Copy)]
pub enum Form {
    /// a flat face
    Flat([f32; 3]),
    /// a ball centred at (cx, cy) of radius r px
    Sphere(f32, f32, f32),
    /// an upright cylinder around x = cx, radius r px
    CylV(f32, f32),
    /// a lying cylinder around y = cy, radius r px
    CylH(f32, f32),
}
pub const FRONT: Form = Form::Flat([0.0, 0.0, 1.0]);
pub const TOP: Form = Form::Flat([0.0, 0.94, 0.34]);
pub const RIGHT: Form = Form::Flat([0.9, 0.0, 0.44]);
pub const LEFT: Form = Form::Flat([-0.9, 0.0, 0.44]);
pub const UNDER: Form = Form::Flat([0.0, -0.9, 0.44]);

/// what a pattern says about one pixel of an object
#[derive(Clone, Copy)]
pub enum Px {
    /// the ramp step moves by this much (a mortar line −1, a highlight +1)
    Step(i8),
    /// the pixel becomes another material at a fixed step (a lit window pane, a painted sign)
    Mat(MatId, u8),
    /// leave it
    Keep,
}

#[derive(Clone, Copy)]
pub struct Obj {
    pub name: &'static str,
    pub mat: MatId,
    /// depth plane: 0 farthest; higher is nearer the viewer
    pub plane: u8,
    /// it blocks light for things behind it
    pub cast: bool,
    /// meant to hang in the air: say why (a hologram, a flying car, rain)
    pub floats: Option<&'static str>,
    /// it stands on a floor at this screen row and casts a drop shadow onto it
    pub ground: Option<i32>,
    /// drawn by `body()` (a jointed figure)
    pub body: bool,
    /// a figure deliberately drawn another way (blocky, iconic, a pictogram): say why
    pub stylised: Option<&'static str>,
}
impl Obj {
    pub fn new(name: &'static str, mat: MatId, plane: u8) -> Self { Obj { name, mat, plane, cast: true, floats: None, ground: None, body: false, stylised: None } }
    pub fn stylised(mut self, why: &'static str) -> Self { self.stylised = Some(why); self }
    pub fn floats(mut self, why: &'static str) -> Self { self.floats = Some(why); self }
    pub fn ground(mut self, y: i32) -> Self { self.ground = Some(y); self }
    pub fn no_cast(mut self) -> Self { self.cast = false; self }
}

#[derive(Clone, Copy, Debug)]
pub struct Light { pub x: f32, pub y: f32, pub plane: f32, pub family: usize, pub power: f32, pub reach: f32, pub src: u16 }

pub struct Look {
    /// light from the sky on every surface, in ramp-step units (0–1)
    pub ambient: f32,
    /// the family whose colour that ambient light has (the shade's hue)
    pub ambient_family: Option<usize>,
    /// px of depth between two planes, for light direction and falloff
    pub plane_depth: f32,
    /// share of the border row between two steps that takes the brighter step (0 hard edges, 0.5 a half dither)
    pub soft: f32,
    /// how lit a pixel must be by one light before it takes that light's tint (0–1 share)
    pub tint_share: f32,
    /// at most this many light samples per frame (the weakest neighbours merge)
    pub max_lights: usize,
    /// drop shadows: how flat a shadow lies on the floor (0 a line, 1 as tall as the object)
    pub floor_squash: f32,
    /// where receding sides point (one-point view), px; None: the frame's centre
    pub vanish: Option<(f32, f32)>,
    /// an extrusion of depth d shows d px of side at this distance from the vanishing point; None: half the width
    pub focal: Option<f32>,
    /// where the sky light comes from (x right, y up, z toward the viewer): faces turned to it take more of it,
    /// so a front, a side and a top read as three values
    pub sky_dir: [f32; 3],
    /// contact shadow: how much of the sky light a pixel loses when things sit above or against it (0–1)
    pub contact: f32,
    /// how far that reaches, px
    pub contact_reach: f32,
}
impl Default for Look {
    fn default() -> Self { Look { ambient: 0.3, ambient_family: None, plane_depth: 24.0, soft: 0.18, tint_share: 0.45, max_lights: 64, floor_squash: 0.3, vanish: None, focal: None, sky_dir: [0.0, 1.0, 0.0], contact: 0.6, contact_reach: 6.0 } }
}

pub struct Frame<'s> {
    pub w: usize,
    pub h: usize,
    /// seconds into the loop, and the frame index
    pub t: f32,
    pub f: usize,
    pub setup: &'s Setup,
    pub look: Look,
    mat: Vec<u16>,
    plane: Vec<u8>,
    oid: Vec<u16>,
    nrm: Vec<[i8; 3]>,
    pat: Vec<i8>,
    fix: Vec<u8>,
    pub objs: Vec<(Obj, [i32; 4])>,
    /// per object: it continues off frame or behind something (so it is held by what hides it)
    cont: Vec<bool>,
    pub lights: Vec<Light>,
}

impl<'s> Frame<'s> {
    pub fn new(setup: &'s Setup, w: usize, h: usize, t: f32, f: usize) -> Self {
        let n = w * h;
        Frame { w, h, t, f, setup, look: Look::default(), mat: vec![NONE; n], plane: vec![0; n], oid: vec![NONE; n], nrm: vec![[0, 0, 127]; n], pat: vec![0; n], fix: vec![255; n], objs: vec![], cont: vec![], lights: vec![] }
    }
    /// start an object; draw its shapes with the returned id
    pub fn obj(&mut self, o: Obj) -> u16 { self.objs.push((o, [i32::MAX, i32::MAX, i32::MIN, i32::MIN])); self.cont.push(false); (self.objs.len() - 1) as u16 }

    #[inline]
    pub fn put(&mut self, id: u16, x: i32, y: i32, form: Form) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { self.cont[id as usize] = true; return; }
        let i = y as usize * self.w + x as usize;
        let o = self.objs[id as usize].0;
        if self.oid[i] != NONE && self.oid[i] != id { self.cont[id as usize] = true; let k = self.oid[i] as usize; self.cont[k] = true; }
        if self.oid[i] != NONE && self.plane[i] > o.plane { return; }   // a nearer plane already holds this px
        let n = match form {
            Form::Flat(n) => n,
            Form::Sphere(cx, cy, r) => { let (dx, dy) = ((x as f32 + 0.5 - cx) / r, (cy - y as f32 - 0.5) / r); let z = (1.0 - dx * dx - dy * dy).max(0.0).sqrt(); [dx, dy, z] }
            Form::CylV(cx, r) => { let dx = ((x as f32 + 0.5 - cx) / r).clamp(-1.0, 1.0); [dx, 0.0, (1.0 - dx * dx).sqrt()] }
            Form::CylH(cy, r) => { let dy = ((cy - y as f32 - 0.5) / r).clamp(-1.0, 1.0); [0.0, dy, (1.0 - dy * dy).sqrt()] }
        };
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        self.nrm[i] = [(n[0] / l * 127.0) as i8, (n[1] / l * 127.0) as i8, (n[2] / l * 127.0) as i8];
        self.mat[i] = o.mat; self.plane[i] = o.plane; self.oid[i] = id; self.pat[i] = 0; self.fix[i] = 255;
        let b = &mut self.objs[id as usize].1;
        b[0] = b[0].min(x); b[1] = b[1].min(y); b[2] = b[2].max(x); b[3] = b[3].max(y);
    }
    pub fn rect(&mut self, id: u16, x: i32, y: i32, w: i32, h: i32, form: Form) { for j in y..y + h { for i in x..x + w { self.put(id, i, j, form); } } }
    pub fn ellipse(&mut self, id: u16, cx: f32, cy: f32, rx: f32, ry: f32, form: Form) {
        for y in (cy - ry).floor() as i32..=(cy + ry).ceil() as i32 { for x in (cx - rx).floor() as i32..=(cx + rx).ceil() as i32 {
            let (dx, dy) = ((x as f32 + 0.5 - cx) / rx, (y as f32 + 0.5 - cy) / ry);
            if dx * dx + dy * dy <= 1.0 { self.put(id, x, y, form); }
        } }
    }
    pub fn poly(&mut self, id: u16, pts: &[(f32, f32)], form: Form) {
        let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        for y in y0.floor() as i32..=y1.ceil() as i32 {
            let yc = y as f32 + 0.5;
            let mut xs: Vec<f32> = vec![];
            for k in 0..pts.len() { let (a, b) = (pts[k], pts[(k + 1) % pts.len()]); if (a.1 > yc) != (b.1 > yc) { xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0)); } }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for p in xs.chunks(2) { if p.len() == 2 { for x in (p[0] - 0.5).ceil() as i32..=(p[1] - 0.5).floor() as i32 { self.put(id, x, y, form); } } }
        }
    }
    /// a pixel-perfect line, `t` px thick
    pub fn line(&mut self, id: u16, x0: i32, y0: i32, x1: i32, y1: i32, t: i32, form: Form) {
        let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
        let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            self.rect(id, x, y, t, t, form);
            if x == x1 && y == y1 { break; }
            let e2 = 2 * err;
            if e2 >= dy { err += dy; x += sx; }
            if e2 <= dx { err += dx; y += sy; }
        }
    }
    /// a box: its front face, extruded `d` deep (see `extrude`)
    pub fn block(&mut self, id: u16, x: i32, y: i32, w: i32, h: i32, d: i32) {
        self.rect(id, x, y, w, h, FRONT);
        self.sweep(id, [x, y, x + w - 1, y + h - 1], &|_, _| true, d);
    }
    fn vanish(&self) -> (f32, f32) { self.look.vanish.unwrap_or((self.w as f32 / 2.0, self.h as f32 / 2.0)) }
    /// give everything the object holds so far a depth of `d`: its silhouette sweeps toward the vanishing point,
    /// and the swept px become side faces (a left/right side or a top/underside, each with its true direction, so
    /// lights shade them apart from the front). Call it after the object's shapes, before its pattern.
    pub fn extrude(&mut self, id: u16, d: i32) {
        let b = self.objs[id as usize].1;
        if b[0] > b[2] { return; }
        self.sweep(id, b, &|_, _| true, d);
    }
    /// sweep the px inside box `b` that `inside` accepts (and the object holds) toward the vanishing point
    fn sweep(&mut self, id: u16, b: [i32; 4], inside: &dyn Fn(i32, i32) -> bool, d: i32) {
        let b = [b[0].max(0), b[1].max(0), b[2].min(self.w as i32 - 1), b[3].min(self.h as i32 - 1)];
        if b[0] > b[2] || b[1] > b[3] || d <= 0 { return; }
        let (vx, vy) = self.vanish();
        let f = self.look.focal.unwrap_or(self.w as f32 / 2.0);
        let plane = self.objs[id as usize].0.plane;
        let (bw, bh) = ((b[2] - b[0] + 1) as usize, (b[3] - b[1] + 1) as usize);
        let front: Vec<bool> = (0..bw * bh).map(|k| { let (x, y) = (b[0] + (k % bw) as i32, b[1] + (k / bw) as i32); self.oid[y as usize * self.w + x as usize] == id && inside(x, y) }).collect();
        let is_front = |x: i32, y: i32| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3] && front[(y - b[1]) as usize * bw + (x - b[0]) as usize];
        let mut side: Vec<(i32, i32, [f32; 3])> = vec![];
        for y in b[1]..=b[3] { for x in b[0]..=b[2] {
            if !is_front(x, y) { continue; }
            let (ox, oy) = ((vx - x as f32 - 0.5) * d as f32 / f, (vy - y as f32 - 0.5) * d as f32 / f);
            let len = ox.abs().max(oy.abs()).round() as i32;
            if len == 0 { continue; }
            let (sx, sy) = (if ox.abs() >= 0.5 { ox.signum() as i32 } else { 0 }, if oy.abs() >= 0.5 { oy.signum() as i32 } else { 0 });
            // only edges that face the sweep make a side: an outside neighbour in the sweep's direction
            let ex = sx != 0 && !is_front(x + sx, y);
            let ey = sy != 0 && !is_front(x, y + sy);
            if !ex && !ey { continue; }
            // the face we see: toward the vanishing point (a box left of it shows its right side; below it, its top)
            let n = if ex && (!ey || ox.abs() >= oy.abs()) { [sx as f32, 0.0, 0.3] } else { [0.0, -sy as f32, 0.3] };
            for k in 1..=len {
                let t = k as f32 / len as f32;
                side.push(((x as f32 + ox * t).round() as i32, (y as f32 + oy * t).round() as i32, n));
            }
        } }
        for (x, y, n) in side {
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { self.cont[id as usize] = true; continue; }
            if is_front(x, y) || self.oid[y as usize * self.w + x as usize] == id { continue; }
            let i = y as usize * self.w + x as usize;
            // sides lie behind the front: they never cover another object on this plane or a nearer one
            if self.oid[i] != NONE && self.oid[i] != id && self.plane[i] >= plane { self.cont[id as usize] = true; continue; }
            self.put(id, x, y, Form::Flat(n));
        }
    }
    /// run a pattern over every pixel the object holds: `f(x, y, u, v)` with u, v from the object's top-left
    pub fn pattern(&mut self, id: u16, f: impl Fn(i32, i32, i32, i32) -> Px) {
        let b = self.objs[id as usize].1;
        if b[0] > b[2] { return; }
        for y in b[1]..=b[3] { for x in b[0]..=b[2] {
            let i = y as usize * self.w + x as usize;
            if self.oid[i] != id { continue; }
            match f(x, y, x - b[0], y - b[1]) { Px::Step(s) => self.pat[i] = s, Px::Mat(m, s) => { self.mat[i] = m; self.fix[i] = s; } Px::Keep => {} }
        } }
    }

    // ------------------------------------------------------------------ rendering
    fn emissive(&self, i: usize) -> Option<crate::setup::Emit> { if self.mat[i] == NONE { None } else { self.setup.mat(self.mat[i]).opts.emit } }

    /// light samples from every emissive pixel, grouped per object into cells of `spacing` px
    fn gather_lights(&mut self) {
        use std::collections::HashMap;
        let mut cells: HashMap<(u16, u16, i32, i32), (f32, f32, u32, crate::setup::Emit)> = HashMap::new();
        for i in 0..self.w * self.h {
            if let Some(e) = self.emissive(i) {
                let (x, y, s) = ((i % self.w) as i32, (i / self.w) as i32, e.spacing.max(1) as i32);
                let c = cells.entry((self.oid[i], self.mat[i], x / s, y / s)).or_insert((0.0, 0.0, 0, e));
                c.0 += x as f32; c.1 += y as f32; c.2 += 1;
            }
        }
        let mut per_obj: HashMap<(u16, u16), u32> = HashMap::new();
        for ((o, m, _, _), c) in &cells { *per_obj.entry((*o, *m)).or_default() += c.2; }
        let mut ls: Vec<Light> = cells.iter().map(|((o, m, _, _), (sx, sy, n, e))| {
            let share = *n as f32 / per_obj[&(*o, *m)] as f32;
            Light { x: sx / *n as f32 + 0.5, y: sy / *n as f32 + 0.5, plane: self.objs[*o as usize].0.plane as f32 + 0.5, family: e.family, power: e.power * share, reach: e.reach, src: *o }
        }).collect();
        ls.sort_by(|a, b| (a.x, a.y, a.src).partial_cmp(&(b.x, b.y, b.src)).unwrap());   // a fixed order: frames do not shuffle
        while ls.len() > self.look.max_lights {
            let wi = (0..ls.len()).min_by(|&a, &b| ls[a].power.partial_cmp(&ls[b].power).unwrap()).unwrap();
            let a = ls.remove(wi);
            let ni = (0..ls.len()).min_by(|&p, &q| ((ls[p].x - a.x).hypot(ls[p].y - a.y)).partial_cmp(&(ls[q].x - a.x).hypot(ls[q].y - a.y)).unwrap()).unwrap();
            let b = &mut ls[ni]; let w = a.power + b.power;
            b.x = (a.x * a.power + b.x * b.power) / w; b.y = (a.y * a.power + b.y * b.power) / w; b.power = w;
        }
        self.lights.extend(ls);
    }
    /// drop shadows: each grounded object's mask, projected away from each light onto the floor rows
    fn drop_shadows(&self) -> Vec<u64> {
        let mut m = vec![0u64; self.w * self.h];
        for (oi, (o, b)) in self.objs.iter().enumerate() {
            let Some(g) = o.ground else { continue };
            if !o.cast || b[0] > b[2] { continue; }
            for (li, l) in self.lights.iter().enumerate().take(64) {
                if l.src as usize == oi { continue; }
                let lh = g as f32 - l.y;   // light height above this floor, px
                if lh <= 1.0 { continue; }
                let dir = if l.plane < o.plane as f32 + 0.5 { 1.0 } else { -1.0 };   // light behind: the shadow comes toward us
                for y in b[1]..=b[3].min(g) { for x in b[0]..=b[2] {
                    let i = y as usize * self.w + x as usize;
                    if self.oid[i] as usize != oi { continue; }
                    // this px and the one below it project to two floor points: fill between them, so the shadow is a solid shape
                    let proj = |h: f32| (x as f32 + 0.5 + (x as f32 + 0.5 - l.x) * h / (lh - h), g as f32 + dir * h * self.look.floor_squash);
                    let h = (g - y) as f32;
                    if h >= lh - 0.5 { continue; }
                    let (a, c) = (proj(h), proj((h - 1.0).max(0.0)));
                    let n = (a.0 - c.0).abs().max((a.1 - c.1).abs()).ceil().max(1.0) as i32;
                    for k in 0..=n {
                        let t = k as f32 / n as f32;
                        let (xi, yi) = ((a.0 + (c.0 - a.0) * t).floor() as i32, (a.1 + (c.1 - a.1) * t).floor() as i32);
                        if xi < 0 || yi < 0 || xi >= self.w as i32 || yi >= self.h as i32 { continue; }
                        let j = yi as usize * self.w + xi as usize;
                        if self.oid[j] as usize != oi && self.plane[j] <= o.plane { m[j] |= 1 << li; }
                    }
                } }
            }
        }
        m
    }
    /// the sky light's cast shadows: each grounded object's mask laid along the floor, away from `sky_dir`
    /// (a sky behind the scene, z < 0, throws shadows toward the viewer)
    fn sky_shadows(&self) -> Vec<bool> {
        let mut m = vec![false; self.w * self.h];
        let sd = self.look.sky_dir;
        if sd[1] <= 0.05 { return m; }
        let (kx, ky) = (-sd[0] / sd[1], -sd[2] / sd[1] * self.look.floor_squash);
        for (oi, (o, b)) in self.objs.iter().enumerate() {
            let Some(g) = o.ground else { continue };
            if !o.cast || b[0] > b[2] { continue; }
            for y in b[1]..=b[3].min(g) { for x in b[0]..=b[2] {
                if self.oid[y as usize * self.w + x as usize] as usize != oi { continue; }
                let h = (g - y) as f32;
                for hh in [h, (h - 0.5).max(0.0)] {
                    let (xi, yi) = ((x as f32 + 0.5 + kx * hh).floor() as i32, (g as f32 + ky * hh).floor() as i32);
                    if xi < 0 || yi < 0 || xi >= self.w as i32 || yi >= self.h as i32 { continue; }
                    let j = yi as usize * self.w + xi as usize;
                    if self.oid[j] as usize != oi && self.plane[j] <= o.plane { m[j] = true; }
                }
            } }
        }
        m
    }
    #[inline]
    fn blocked(&self, i: usize, l: &Light) -> bool {
        let (x, y, zp) = ((i % self.w) as f32 + 0.5, (i / self.w) as f32 + 0.5, self.plane[i] as f32);
        let own = self.oid[i];
        // other planes between the pixel and the light: where the line crosses each, is something there?
        let (lo, hi) = if l.plane > zp { (zp as u8 + 1, l.plane.floor() as u8) } else { (l.plane.ceil() as u8, zp as u8 - 1) };
        if (l.plane - zp).abs() >= 1.0 {
            for p in lo..=hi {
                let t = (p as f32 - zp) / (l.plane - zp);
                let (sx, sy) = (x + (l.x - x) * t, y + (l.y - y) * t);
                if sx < 0.0 || sy < 0.0 || sx >= self.w as f32 || sy >= self.h as f32 { continue; }
                let j = sy as usize * self.w + sx as usize;
                if self.plane[j] == p && self.oid[j] != l.src && self.oid[j] != NONE && self.objs[self.oid[j] as usize].0.cast { return true; }
            }
        }
        // the pixel's own plane: march toward the light through it, only for a light on this plane (a light in front
        // leaves the plane at once, so a door set in a wall never shades the wall)
        if (l.plane - zp).abs() >= 1.0 { return false; }
        let (dx, dy) = (l.x - x, l.y - y);
        let d = dx.hypot(dy);
        let n = (d / 2.0).min(60.0) as i32;
        for k in 2..n {
            let t = k as f32 * 2.0 / d;
            let j = (y + dy * t) as usize * self.w + (x + dx * t) as usize;
            let oj = self.oid[j];
            if oj != own && oj != l.src && oj != NONE && self.plane[j] == self.plane[i] && self.objs[oj as usize].0.cast && self.emissive(j).is_none() { return true; }
        }
        false
    }

    /// light, glow, outline, clean: the frame as palette indices
    /// light, glow, outline, clean: the frame as palette indices, and its share of lone px (particles excluded)
    pub fn render_stats(mut self) -> (Vec<u8>, f32) {
        self.gather_lights();
        let drop = self.drop_shadows();
        let sky_shade = self.sky_shadows();
        // PXR_PROBE="x,y": which object holds that px, its plane and normal (debugging a scene)
        if let Some((px, py)) = std::env::var("PXR_PROBE").ok().and_then(|s| { let v: Vec<usize> = s.split(',').filter_map(|p| p.trim().parse().ok()).collect(); (v.len() == 2).then(|| (v[0], v[1])) }) {
            if self.f == 0 && px < self.w && py < self.h {
                let i = py * self.w + px;
                let o = self.oid[i];
                let name = if o == NONE { "nothing" } else { self.objs[o as usize].0.name };
                eprintln!("probe {px},{py}: {name} plane {} normal {:?}", self.plane[i], self.nrm[i]);
            }
        }
        let (w, h) = (self.w, self.h);
        let me = &self;
        // 1. light: per pixel a ramp step and the family that tints it
        let lit: Vec<(i8, i8)> = (0..w * h).into_par_iter().map(|i| {
            let m = me.mat[i];
            if m == NONE { return (0, -1); }
            let mat = me.setup.mat(m);
            let n = mat.ramp.len() as i32;
            if me.fix[i] != 255 { return (me.fix[i] as i8, -2); }
            if mat.opts.emit.is_some() {
                let (x, y) = (i % w, i / w);
                let inner = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().all(|(ax, ay)| {
                    let (nx, ny) = (x as i32 + ax, y as i32 + ay);
                    nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && me.mat[ny as usize * w + nx as usize] == m
                });
                return ((if inner { n - 1 } else { n - 2 }).max(0) as i8, -2);
            }
            if mat.opts.unlit { return (me.pat[i].clamp(0, n as i8 - 1), -2); }
            let nr = me.nrm[i];
            let mut nv = [nr[0] as f32 / 127.0, nr[1] as f32 / 127.0, nr[2] as f32 / 127.0];
            let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
            // a silhouette edge turns away from the viewer toward the outside: lights behind catch it (rim light)
            {
                let (px_, py_) = (i % w, i / w);
                let mut out = [0f32; 2];
                for (ax, ay) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (px_ as i32 + ax, py_ as i32 + ay);
                    if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { continue; }
                    let j = ny as usize * w + nx as usize;
                    if me.oid[j] != me.oid[i] && me.plane[j] < me.plane[i] { out[0] += ax as f32; out[1] -= ay as f32; }
                }
                if out[0] != 0.0 || out[1] != 0.0 {
                    let l = out[0].hypot(out[1]);
                    nv = [nv[0] * 0.35 + out[0] / l * 0.9, nv[1] * 0.35 + out[1] / l * 0.9, nv[2] * 0.35 - 0.25];
                    let ln = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt();
                    nv = [nv[0] / ln, nv[1] / ln, nv[2] / ln];
                }
            }
            // contact shadow: sky light is blocked by other casting things above or beside this px, on its plane or nearer
            let occ = {
                let r = me.look.contact_reach;
                let (px_, py_) = ((i % w) as i32, (i / w) as i32);
                let mut hit = 0.0;
                let mut all = 0.0;
                for (ax, ay, wt) in [(0.0, -1.0, 1.0), (-0.7, -0.7, 0.8), (0.7, -0.7, 0.8), (-1.0, 0.0, 0.5), (1.0, 0.0, 0.5)] {
                    for s in [0.34f32, 0.67, 1.0] {
                        let (qx, qy) = (px_ + (ax * r * s).round() as i32, py_ + (ay * r * s).round() as i32);
                        all += wt;
                        if qx < 0 || qy < 0 || qx as usize >= w || qy as usize >= h { continue; }
                        let j = qy as usize * w + qx as usize;
                        let oj = me.oid[j];
                        // nearer planes press on it from any side; on its own plane only what sits straight above (a slab over a wall, not a door beside it)
                        let near = me.plane[j] > me.plane[i] || (me.plane[j] == me.plane[i] && ax == 0.0);
                        if oj != NONE && oj != me.oid[i] && near && me.objs[oj as usize].0.cast && me.emissive(j).is_none() { hit += wt / s; }
                    }
                }
                (hit / all).min(1.0)
            };
            let sd = me.look.sky_dir;
            let sl = (sd[0] * sd[0] + sd[1] * sd[1] + sd[2] * sd[2]).sqrt().max(1e-6);
            let facing = (nv[0] * sd[0] + nv[1] * sd[1] + nv[2] * sd[2]) / sl;
            let amb = me.look.ambient * (0.15 + 0.85 * facing.max(0.0)) * (1.0 - me.look.contact * occ) * if sky_shade[i] { 1.0 - me.look.contact } else { 1.0 };
            let mut fam = vec![0f32; me.setup.families.len().max(1)];
            if let Some(a) = me.look.ambient_family { fam[a] += amb; }
            let mut v = amb;
            for (li, l) in me.lights.iter().enumerate() {
                if l.src == me.oid[i] { continue; }
                let dz = (l.plane - me.plane[i] as f32) * me.look.plane_depth;
                let lv = [l.x - x, y - l.y, dz];
                let d = (lv[0] * lv[0] + lv[1] * lv[1] + lv[2] * lv[2]).sqrt().max(1.0);
                if d > l.reach { continue; }
                let ndl = (nv[0] * lv[0] + nv[1] * lv[1] + nv[2] * lv[2]) / d;
                if ndl <= 0.0 { continue; }
                let fall = (1.0 - d / l.reach).powi(2) / (1.0 + (d / (l.reach * 0.45)).powi(2));   // softened inverse square, zero at reach
                let mut c = l.power * fall * ndl;
                if mat.opts.shine > 0.0 {
                    let r = [2.0 * ndl * nv[0] - lv[0] / d, 2.0 * ndl * nv[1] - lv[1] / d, 2.0 * ndl * nv[2] - lv[2] / d];
                    c += l.power * fall * mat.opts.shine * r[2].max(0.0).powi(12);
                }
                if c < 0.01 { continue; }
                if li < 64 && drop[i] & (1 << li) != 0 { continue; }
                if me.blocked(i, l) { continue; }
                v += c; fam[l.family] += c;
            }
            // value → a ramp step, the band between two steps dithered
            let s = v * (n - 1) as f32 + me.pat[i] as f32;
            // flat areas of one step; the border between two steps is dithered after (step 1b)
            let step = (s.round() as i32).clamp(0, n - 1);
            // the family that tints it: the one that gives most of the light, dithered at the share's edge
            let (bf, bc) = fam.iter().enumerate().fold((0, 0.0), |a, (j, c)| if *c > a.1 { (j, *c) } else { a });
            let share = if v > 1e-4 { bc / v } else { 0.0 };
            let t = ((share - me.look.tint_share) / 0.08 + 0.5).clamp(0.0, 1.0);
            let tinted = !mat.tint.is_empty() && bc > 0.02 && bayer(i % w, i / w) < t;
            (step as i8, if tinted { bf as i8 } else { -1 })
        }).collect();
        let mut step: Vec<i8> = lit.iter().map(|p| p.0).collect();
        let mut tint: Vec<i8> = lit.iter().map(|p| p.1).collect();
        // 1b. where a lit area meets the next step up on the same object, its edge row takes the brighter step in
        //     2 px dither cells: a hand-dithered border, never a dithered face. `soft` 0 turns it off.
        if self.look.soft > 0.0 {
            let src = step.clone();
            for i in 0..w * h {
                if lit[i].1 == -2 || self.mat[i] == NONE { continue; }
                let (x, y) = (i % w, i / w);
                let up = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|(ax, ay)| {
                    let (nx, ny) = (x as i32 + ax, y as i32 + ay);
                    if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { return false; }
                    let j = ny as usize * w + nx as usize;
                    self.oid[j] == self.oid[i] && lit[j].1 != -2 && self.pat[j] == self.pat[i] && src[j] == src[i] + 1
                });
                if up && bayer(x, y) < self.look.soft.min(1.0) { step[i] += 1; }
            }
        }
        // 1c. a fold between two faces of one object: the edge row of the face turned more to the sky catches it,
        //     one step brighter (a pixel artist's bevel line; it is what makes a top read as a top)
        {
            let sd = self.look.sky_dir;
            let face = |i: usize| { let n = self.nrm[i]; (n[0] as f32 * sd[0] + n[1] as f32 * sd[1] + n[2] as f32 * sd[2]) / 127.0 };
            let src = step.clone();
            for i in 0..w * h {
                if lit[i].1 == -2 || self.mat[i] == NONE { continue; }
                let (x, y) = (i % w, i / w);
                let n0 = self.nrm[i];
                let fold = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|(ax, ay)| {
                    let (nx, ny) = (x as i32 + ax, y as i32 + ay);
                    if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { return false; }
                    let j = ny as usize * w + nx as usize;
                    if self.oid[j] != self.oid[i] || lit[j].1 == -2 { return false; }
                    let n1 = self.nrm[j];
                    let dot = (n0[0] as f32 * n1[0] as f32 + n0[1] as f32 * n1[1] as f32 + n0[2] as f32 * n1[2] as f32) / (127.0 * 127.0);
                    dot < 0.75 && face(i) > face(j) + 0.1
                });
                if fold { let n = self.setup.mat(self.mat[i]).ramp.len() as i8; step[i] = (src[i] + 1).min(n - 1); }
            }
        }
        // 2. glow: rings around emissive pixels raise the steps of what they cover, in the emitter's colour
        let mut dist = vec![u8::MAX; w * h];
        let mut fam = vec![0u8; w * h];
        let mut frontier: Vec<usize> = vec![];
        let mut reach = vec![0u8; w * h];
        for i in 0..w * h { if let Some(e) = self.emissive(i) { if e.glow > 0 { dist[i] = 0; fam[i] = e.family as u8; reach[i] = e.glow; frontier.push(i); } } }
        for r in 1..=3u8 {
            let mut next = vec![];
            for &i in &frontier {
                if reach[i] < r { continue; }
                let (x, y) = (i % w, i / w);
                for (ax, ay) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (x as i32 + ax, y as i32 + ay);
                    if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { continue; }
                    let j = ny as usize * w + nx as usize;
                    if dist[j] <= r { continue; }
                    dist[j] = r; fam[j] = fam[i]; reach[j] = reach[i]; next.push(j);
                }
            }
            frontier = next;
        }
        for i in 0..w * h {
            let d = dist[i];
            if d == 0 || d == u8::MAX || self.mat[i] == NONE || self.emissive(i).is_some() { continue; }
            let mat = self.setup.mat(self.mat[i]);
            let n = mat.ramp.len() as i8;
            let b = bayer(i % w, i / w);
            let (add, chance) = match d { 1 => (2, 1.0), 2 => (1, 0.75), _ => (1, 0.35) };
            if b < chance {
                step[i] = (step[i] + add).min(n - 1);
                if !mat.tint.is_empty() && tint[i] != -2 { tint[i] = fam[i] as i8; }
            }
        }
        // 3. selective outline: one step darker where an outlined object meets something farther or nothing
        for i in 0..w * h {
            let m = self.mat[i];
            if m == NONE || !self.setup.mat(m).opts.outline || self.fix[i] != 255 { continue; }
            let (x, y) = (i % w, i / w);
            let edge = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().any(|(ax, ay)| {
                let (nx, ny) = (x as i32 + ax, y as i32 + ay);
                if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { return false; }
                let j = ny as usize * w + nx as usize;
                self.oid[j] != self.oid[i] && (self.oid[j] == NONE || self.plane[j] < self.plane[i])
            });
            if edge { step[i] = (step[i] - 1).max(0); }
        }
        // 4. compose indices
        let mut idx: Vec<u8> = (0..w * h).map(|i| {
            let m = self.mat[i];
            if m == NONE { return 0; }
            let mat = self.setup.mat(m);
            let k = (step[i].max(0) as usize).min(mat.ramp.len() - 1);
            if tint[i] >= 0 && (tint[i] as usize) < mat.tint.len() { mat.tint[tint[i] as usize][k] } else { mat.ramp[k] }
        }).collect();
        // 5. clean: a lone px (no 4-neighbour shares its colour) takes the nearest colour among its neighbours,
        //    preferring its own object's; emitters, fixed px and particles keep theirs
        let src = idx.clone();
        for y in 1..h - 1 { for x in 1..w - 1 {
            let i = y * w + x;
            if self.emissive(i).is_some() || self.fix[i] != 255 { continue; }
            let o = self.oid[i];
            if o != NONE { let ob = &self.objs[o as usize].0; if ob.floats.is_some() && !ob.cast { continue; } }
            let nb = [i - 1, i + 1, i - w, i + w];
            if nb.iter().any(|&j| src[j] == src[i]) { continue; }
            let me = self.setup.lab[src[i] as usize];
            let pick = |own: bool| nb.iter().filter(|&&j| !own || self.oid[j] == o).min_by(|&&a, &&b| {
                let (da, db) = (crate::color::dist(me, self.setup.lab[src[a] as usize]), crate::color::dist(me, self.setup.lab[src[b] as usize]));
                da.partial_cmp(&db).unwrap()
            }).copied();
            if let Some(j) = pick(true).or_else(|| pick(false)) { idx[i] = src[j]; }
        } }
        // lone px, not counting particles (objects that float and cast nothing: rain, sparks)
        let mut lone = 0usize;
        for y in 1..h - 1 { for x in 1..w - 1 {
            let i = y * w + x;
            let c = idx[i];
            if idx[i - 1] == c || idx[i + 1] == c || idx[i - w] == c || idx[i + w] == c { continue; }
            let o = self.oid[i];
            if o != NONE { let ob = self.objs[o as usize].0; if ob.floats.is_some() && !ob.cast { continue; } }
            lone += 1;
        } }
        (idx, lone as f32 / (w * h) as f32)
    }
    /// the frame as palette indices
    pub fn render(self) -> Vec<u8> { self.render_stats().0 }

    /// objects that touch nothing and do not say why (sky and frame-edge objects count as anchored)
    pub fn unsupported(&self) -> Vec<&'static str> {
        let (w, h) = (self.w, self.h);
        let mut touched = self.cont.clone();
        for i in 0..w * h {
            let o = self.oid[i];
            if o == NONE { continue; }
            let (x, y) = (i % w, i / w);
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 { touched[o as usize] = true; continue; }
            for j in [i - 1, i + 1, i - w, i + w] { if self.oid[j] != NONE && self.oid[j] != o && !self.setup.mat(self.mat[j]).opts.unlit { touched[o as usize] = true; } }
        }
        self.objs.iter().enumerate().filter(|(k, (o, b))| b[0] <= b[2] && !touched[*k] && o.floats.is_none() && !self.setup.mat(o.mat).opts.unlit).map(|(_, (o, _))| o.name).collect()
    }
    /// objects named as people that were not drawn with `body()` and not marked `.stylised(why)`
    pub fn unjointed_people(&self) -> Vec<&'static str> {
        const PEOPLE: [&str; 16] = ["person", "people", "figure", "human", "man", "woman", "child", "kid", "pedestrian", "player", "character", "worker", "guard", "girl", "boy", "crowd"];
        let mut out: Vec<&'static str> = vec![];
        for (o, b) in &self.objs {
            if b[0] > b[2] || o.body || o.stylised.is_some() || out.contains(&o.name) { continue; }
            if !o.name.split(|c: char| !c.is_alphanumeric()).any(|w| PEOPLE.contains(&w.to_lowercase().as_str())) { continue; }
            // another part of the same figure (same name) drawn by body() or marked stylised covers it
            if self.objs.iter().any(|(p, _)| p.name == o.name && (p.body || p.stylised.is_some())) { continue; }
            out.push(o.name);
        }
        out
    }
}

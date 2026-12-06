//! One frame. Objects are drawn as pixel clusters; each pixel keeps its material, object, layer, plane, surface
//! direction and depth. Rendering then traces light from every emissive pixel and from the sky through that depth
//! (shadows from every source), mixes the light colours that reach each pixel, adds air by depth, reflections, glow,
//! outline and returns the frame's colours; `run` fits one palette to the whole loop.
use crate::color::{self, Rgb};
use crate::detail::texture_step;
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
    /// this pixel mirrors what stands above it, 0–100 % (a puddle on a matte roof)
    Gloss(u8),
    /// leave it
    Keep,
}

#[derive(Clone, Copy)]
pub struct Obj {
    pub name: &'static str,
    pub mat: MatId,
    /// depth plane: 0 farthest; higher is nearer the viewer (draw order and, without a floor, depth)
    pub plane: u8,
    /// it blocks light for things behind it
    pub cast: bool,
    /// meant to hang in the air: say why (a hologram, a flying car, rain)
    pub floats: Option<&'static str>,
    /// it stands on a floor at this screen row: with `Look::floor` it takes the floor's depth there
    pub ground: Option<i32>,
    /// it is a floor: its depth follows `Look::floor` row by row; it receives shadows but never blocks a ray
    pub floor: bool,
    /// the layer it belongs to (`Frame::layer`); 0 is the main layer
    pub layer: u16,
    /// drawn by `body()` (a jointed figure)
    pub body: bool,
    /// a figure deliberately drawn another way (blocky, iconic, a pictogram): say why
    pub stylised: Option<&'static str>,
}
impl Obj {
    pub fn new(name: &'static str, mat: MatId, plane: u8) -> Self { Obj { name, mat, plane, cast: true, floats: None, ground: None, floor: false, layer: 0, body: false, stylised: None } }
    pub fn floats(mut self, why: &'static str) -> Self { self.floats = Some(why); self }
    pub fn ground(mut self, y: i32) -> Self { self.ground = Some(y); self }
    pub fn floor(mut self) -> Self { self.floor = true; self }
    pub fn layer(mut self, l: u16) -> Self { self.layer = l; self }
    pub fn no_cast(mut self) -> Self { self.cast = false; self }
    pub fn stylised(mut self, why: &'static str) -> Self { self.stylised = Some(why); self }
}

/// a named group of objects: its own parallax against the camera, written out as its own transparent PNG
#[derive(Clone, Debug)]
pub struct Layer { pub name: &'static str, pub parallax: f32 }

#[derive(Clone, Copy, Debug)]
pub struct Light { pub x: f32, pub y: f32, pub z: f32, pub family: usize, pub power: f32, pub reach: f32, pub src: u16 }

/// air between the viewer and far things
#[derive(Clone, Copy)]
pub struct Haze {
    /// the air's colour (usually the sky's, lit by the city)
    pub colour: Rgb,
    /// depth where it starts (nearer than this: clear) and depth where it reaches `max`
    pub from: f32,
    pub to: f32,
    pub max: f32,
    /// how many distinct haze shares the frame uses (pixel-art layers, not a gradient)
    pub levels: u8,
}

#[derive(Clone, Copy)]
pub struct Look {
    /// light from the sky on every surface, in ramp-step units (0–1)
    pub ambient: f32,
    /// the light colour of that sky light (the shade's hue)
    pub ambient_family: Option<usize>,
    /// where the sky light comes from (x right, y up, z toward the viewer)
    pub sky_dir: [f32; 3],
    /// sky light's traced shadows: how far a sky ray looks for a blocker, px (0: none)
    pub sky_reach: f32,
    /// how much sky light a cast sky shadow or a contact takes away (0–1)
    pub contact: f32,
    /// contact shadow reach, px
    pub contact_reach: f32,
    /// where receding sides point (one-point view), px; None: the frame's centre
    pub vanish: Option<(f32, f32)>,
    /// an extrusion of depth d shows d px of side at this distance from the vanishing point; None: half the width
    pub focal: Option<f32>,
    /// depth units between two planes (objects with no floor depth)
    pub plane_depth: f32,
    /// the floor's depth at two screen rows: [row, depth, row, depth]; grounded objects take its depth at their row
    pub floor: Option<[f32; 4]>,
    /// share of the border row between two value steps that takes the brighter step (0 hard, 0.5 half dither)
    pub soft: f32,
    /// at most this many light samples per frame (the weakest neighbours merge)
    pub max_lights: usize,
    /// how finely two light colours mixing on one surface are split: 1 = the stronger wins, 2 = halves, 3 = thirds
    pub mix_steps: u8,
    /// silhouette edges turn outward by this much, so lights behind and beside catch them as rims (0 none, ~1 strong)
    pub rim: f32,
    pub haze: Option<Haze>,
    /// the nearest things lose value: (depth where it starts, depth where it is full, share of value lost)
    pub near: Option<(f32, f32, f32)>,
    /// reflections ripple sideways by up to this many px, at this phase (0–1; drive it with pxr::phase)
    pub ripple: f32,
    pub ripple_phase: f32,
    /// the camera's offset, px; a layer moves by it times its parallax
    pub camera: (f32, f32),
}
impl Default for Look {
    fn default() -> Self {
        Look { ambient: 0.3, ambient_family: None, sky_dir: [0.0, 1.0, 0.0], sky_reach: 0.0, contact: 0.6, contact_reach: 6.0, vanish: None, focal: None,
               plane_depth: 24.0, floor: None, soft: 0.5, max_lights: 256, mix_steps: 2, rim: 0.9, haze: None, near: None, ripple: 0.0, ripple_phase: 0.0, camera: (0.0, 0.0) }
    }
}

/// a rendered frame: its colours, which px the cleanup must leave (lights, particles, fixed marks), and each px's layer
/// `names` holds each object's name by id, so a px can be followed across frames even when ids shift
pub struct Shot { pub rgb: Vec<Rgb>, pub keep: Vec<bool>, pub layer: Vec<u16>, pub oid: Vec<u16>, pub names: Vec<&'static str> }

pub struct Frame<'s> {
    pub w: usize,
    pub h: usize,
    /// seconds into the loop, and the frame index
    pub t: f32,
    pub f: usize,
    pub setup: &'s Setup,
    pub look: Look,
    pub layers: Vec<Layer>,
    mat: Vec<u16>,
    plane: Vec<u8>,
    oid: Vec<u16>,
    nrm: Vec<[i8; 3]>,
    pat: Vec<i8>,
    fix: Vec<u8>,
    pub(crate) gloss: Vec<u8>,
    pub(crate) zoff: Vec<f32>,
    pub objs: Vec<(Obj, [i32; 4])>,
    /// per object: it continues off frame or behind something (so it is held by what hides it)
    cont: Vec<bool>,
    /// per object: how deep it is (its extrusion), for rays passing behind it
    thick: Vec<f32>,
    pub lights: Vec<Light>,
}

impl<'s> Frame<'s> {
    pub fn new(setup: &'s Setup, w: usize, h: usize, t: f32, f: usize) -> Self {
        let n = w * h;
        Frame { w, h, t, f, setup, look: Look::default(), layers: vec![Layer { name: "main", parallax: 1.0 }], mat: vec![NONE; n], plane: vec![0; n], oid: vec![NONE; n],
                nrm: vec![[0, 0, 127]; n], pat: vec![0; n], fix: vec![255; n], gloss: vec![255; n], zoff: vec![0.0; n], objs: vec![], cont: vec![], thick: vec![], lights: vec![] }
    }
    /// a layer: a group that moves `parallax` × the camera (0 fixed to the screen, 1 the main layer, > 1 nearer)
    pub fn layer(&mut self, name: &'static str, parallax: f32) -> u16 { self.layers.push(Layer { name, parallax }); (self.layers.len() - 1) as u16 }
    /// start an object; draw its shapes with the returned id
    pub fn obj(&mut self, o: Obj) -> u16 { self.objs.push((o, [i32::MAX, i32::MAX, i32::MIN, i32::MIN])); self.cont.push(false); self.thick.push(0.0); (self.objs.len() - 1) as u16 }

    #[inline]
    pub fn put(&mut self, id: u16, x: i32, y: i32, form: Form) {
        let o = self.objs[id as usize].0;
        // the layer's parallax: everything it draws shifts against the camera
        let par = self.layers.get(o.layer as usize).map(|l| l.parallax).unwrap_or(1.0);
        let (dx, dy) = ((-self.look.camera.0 * par).round() as i32, (-self.look.camera.1 * par).round() as i32);
        let (x, y) = (x + dx, y + dy);
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { self.cont[id as usize] = true; return; }
        let i = y as usize * self.w + x as usize;
        if self.oid[i] != NONE && self.oid[i] != id { self.cont[id as usize] = true; let k = self.oid[i] as usize; self.cont[k] = true; }
        if self.oid[i] != NONE && self.plane[i] > o.plane { return; }   // a nearer plane already holds this px
        // shapes are given in layer coordinates; forms are relative to the same shift
        let (fx, fy) = ((x - dx) as f32 + 0.5, (y - dy) as f32 + 0.5);
        let n = match form {
            Form::Flat(n) => n,
            Form::Sphere(cx, cy, r) => { let (ax, ay) = ((fx - cx) / r, (cy - fy) / r); let z = (1.0 - ax * ax - ay * ay).max(0.0).sqrt(); [ax, ay, z] }
            Form::CylV(cx, r) => { let ax = ((fx - cx) / r).clamp(-1.0, 1.0); [ax, 0.0, (1.0 - ax * ax).sqrt()] }
            Form::CylH(cy, r) => { let ay = ((cy - fy) / r).clamp(-1.0, 1.0); [0.0, ay, (1.0 - ay * ay).sqrt()] }
        };
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        self.nrm[i] = [(n[0] / l * 127.0) as i8, (n[1] / l * 127.0) as i8, (n[2] / l * 127.0) as i8];
        self.mat[i] = o.mat; self.plane[i] = o.plane; self.oid[i] = id; self.pat[i] = 0; self.fix[i] = 255; self.gloss[i] = 255; self.zoff[i] = 0.0;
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
        let o = self.objs[id as usize].0;
        let par = self.layers.get(o.layer as usize).map(|l| l.parallax).unwrap_or(1.0);
        let (dx, dy) = ((-self.look.camera.0 * par).round() as i32, (-self.look.camera.1 * par).round() as i32);
        self.sweep(id, [x + dx, y + dy, x + dx + w - 1, y + dy + h - 1], d);
    }
    fn vanish(&self) -> (f32, f32) { self.look.vanish.unwrap_or((self.w as f32 / 2.0, self.h as f32 / 2.0)) }
    /// give everything the object holds so far a depth of `d`: its silhouette sweeps toward the vanishing point,
    /// and the swept px become side faces (a left/right side or a top/underside, each with its true direction and
    /// depth, so lights shade them apart from the front and rays pass behind them). After the shapes, before the pattern.
    pub fn extrude(&mut self, id: u16, d: i32) {
        let b = self.objs[id as usize].1;
        if b[0] > b[2] { return; }
        self.sweep(id, b, d);
    }
    /// sweep the px inside screen box `b` that the object holds toward the vanishing point
    fn sweep(&mut self, id: u16, b: [i32; 4], d: i32) {
        let b = [b[0].max(0), b[1].max(0), b[2].min(self.w as i32 - 1), b[3].min(self.h as i32 - 1)];
        if b[0] > b[2] || b[1] > b[3] || d <= 0 { return; }
        let (vx, vy) = self.vanish();
        let f = self.look.focal.unwrap_or(self.w as f32 / 2.0);
        let plane = self.objs[id as usize].0.plane;
        self.thick[id as usize] = self.thick[id as usize].max(d as f32);
        let (bw, bh) = ((b[2] - b[0] + 1) as usize, (b[3] - b[1] + 1) as usize);
        let front: Vec<bool> = (0..bw * bh).map(|k| { let (x, y) = (b[0] + (k % bw) as i32, b[1] + (k / bw) as i32); self.oid[y as usize * self.w + x as usize] == id }).collect();
        let is_front = |x: i32, y: i32| x >= b[0] && x <= b[2] && y >= b[1] && y <= b[3] && front[(y - b[1]) as usize * bw + (x - b[0]) as usize];
        let mut side: Vec<(i32, i32, [f32; 3], f32)> = vec![];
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
                side.push(((x as f32 + ox * t).round() as i32, (y as f32 + oy * t).round() as i32, n, t * d as f32));
            }
        } }
        for (x, y, n, depth) in side {
            if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 { self.cont[id as usize] = true; continue; }
            let i = y as usize * self.w + x as usize;
            if is_front(x, y) || self.oid[i] == id { continue; }
            // sides lie behind the front: they never cover another object on this plane or a nearer one
            if self.oid[i] != NONE && self.oid[i] != id && self.plane[i] >= plane { self.cont[id as usize] = true; continue; }
            // put works in layer coordinates; sweep positions are already on screen
            let o = self.objs[id as usize].0;
            let par = self.layers.get(o.layer as usize).map(|l| l.parallax).unwrap_or(1.0);
            let (dx, dy) = ((-self.look.camera.0 * par).round() as i32, (-self.look.camera.1 * par).round() as i32);
            self.put(id, x - dx, y - dy, Form::Flat(n));
            self.zoff[i] = -depth;
        }
    }
    /// run a pattern over every pixel the object holds: `f(x, y, u, v)` with x, y on screen and u, v from the
    /// object's top-left
    pub fn pattern(&mut self, id: u16, f: impl Fn(i32, i32, i32, i32) -> Px) {
        let b = self.objs[id as usize].1;
        if b[0] > b[2] { return; }
        for y in b[1]..=b[3] { for x in b[0]..=b[2] {
            let i = y as usize * self.w + x as usize;
            if self.oid[i] != id { continue; }
            match f(x, y, x - b[0], y - b[1]) { Px::Step(s) => self.pat[i] = s, Px::Mat(m, s) => { self.mat[i] = m; self.fix[i] = s; } Px::Gloss(g) => self.gloss[i] = g.min(100), Px::Keep => {} }
        } }
    }

    // ------------------------------------------------------------------ rendering
    fn emissive(&self, i: usize) -> Option<crate::setup::Emit> { if self.mat[i] == NONE { None } else { self.setup.mat(self.mat[i]).opts.emit } }
    fn floor_z(&self, y: f32) -> Option<f32> { self.look.floor.map(|f| f[1] + (y - f[0]) / (f[2] - f[0]) * (f[3] - f[1])) }
    /// the depth of the object's front at screen row y (bigger is nearer)
    fn obj_z(&self, o: &Obj, y: f32) -> f32 {
        if o.floor { if let Some(z) = self.floor_z(y) { return z; } }
        if let (Some(g), Some(z)) = (o.ground, self.floor_z(o.ground.unwrap_or(0) as f32)) { let _ = g; return z; }
        o.plane as f32 * self.look.plane_depth
    }

    /// light samples from every emissive pixel, grouped per object into cells of `spacing` px
    fn gather_lights(&mut self, z: &[f32]) {
        use std::collections::HashMap;
        let mut cells: HashMap<(u16, u16, i32, i32), (f32, f32, f32, u32, crate::setup::Emit)> = HashMap::new();
        for i in 0..self.w * self.h {
            if let Some(e) = self.emissive(i) {
                let (x, y, s) = ((i % self.w) as i32, (i / self.w) as i32, e.spacing.max(1) as i32);
                // cells on the object's own grid (from its top-left), so a moving light's samples move with it, never jump
                let b = self.objs[self.oid[i] as usize].1;
                let c = cells.entry((self.oid[i], self.mat[i], (x - b[0]) / s, (y - b[1]) / s)).or_insert((0.0, 0.0, 0.0, 0, e));
                c.0 += x as f32; c.1 += y as f32; c.2 += z[i]; c.3 += 1;
            }
        }
        let mut per_obj: HashMap<(u16, u16), u32> = HashMap::new();
        for ((o, m, _, _), c) in &cells { *per_obj.entry((*o, *m)).or_default() += c.3; }
        let mut ls: Vec<Light> = cells.iter().map(|((o, m, _, _), (sx, sy, sz, n, e))| {
            let share = *n as f32 / per_obj[&(*o, *m)] as f32;
            // the light leaves the face a little in front of it
            Light { x: sx / *n as f32 + 0.5, y: sy / *n as f32 + 0.5, z: sz / *n as f32 + 2.0, family: e.family, power: e.power * share, reach: e.reach, src: *o }
        }).collect();
        ls.sort_by(|a, b| (a.x, a.y, a.src).partial_cmp(&(b.x, b.y, b.src)).unwrap());   // a fixed order: frames do not shuffle
        if std::env::var("PXR_LIGHTS").is_ok() && self.f % 24 == 0 { eprintln!("frame {}: {} light samples before merging", self.f, ls.len()); }
        while ls.len() > self.look.max_lights {
            let wi = (0..ls.len()).min_by(|&a, &b| ls[a].power.partial_cmp(&ls[b].power).unwrap()).unwrap();
            let a = ls.remove(wi);
            let ni = (0..ls.len()).min_by(|&p, &q| ((ls[p].x - a.x).hypot(ls[p].y - a.y)).partial_cmp(&(ls[q].x - a.x).hypot(ls[q].y - a.y)).unwrap()).unwrap();
            let b = &mut ls[ni]; let w = a.power + b.power;
            b.x = (a.x * a.power + b.x * b.power) / w; b.y = (a.y * a.power + b.y * b.power) / w; b.z = (a.z * a.power + b.z * b.power) / w; b.power = w;
        }
        self.lights.extend(ls);
    }
    /// does anything stand between this px (at depth zp) and the point (lx, ly, lz)? A ray marched across the screen
    /// through the depth buffer: a px blocks it when the ray's depth there falls inside that object's slab
    #[inline]
    fn occluded(&self, z: &[f32], i: usize, zp: f32, lx: f32, ly: f32, lz: f32, src: u16) -> bool {
        let (x, y) = ((i % self.w) as f32 + 0.5, (i / self.w) as f32 + 0.5);
        let own = self.oid[i];
        let (dx, dy) = (lx - x, ly - y);
        let n = dx.abs().max(dy.abs());
        if n < 1.5 { return false; }
        let steps = n.min(96.0).ceil() as i32;
        for k in 1..steps {
            let t = k as f32 / steps as f32;
            let (sx, sy) = (x + dx * t, y + dy * t);
            if sx < 0.0 || sy < 0.0 || sx >= self.w as f32 || sy >= self.h as f32 { return false; }
            let j = sy as usize * self.w + sx as usize;
            let o = self.oid[j];
            if o == NONE || o == own || o == src { continue; }
            let ob = &self.objs[o as usize].0;
            if !ob.cast || ob.floor { continue; }
            let m = self.setup.mat(self.mat[j]);
            if m.opts.unlit || m.opts.emit.is_some() { continue; }
            let zr = zp + (lz - zp) * t;
            let thick = self.thick[o as usize].max(self.look.plane_depth * 0.5);
            if zr <= z[j] + 0.5 && zr >= z[j] - thick - 0.5 { return true; }
        }
        false
    }

    /// light, shadow, colour, air, reflection, glow, outline: the frame's colours
    pub fn render(mut self) -> Shot {
        let (w, h) = (self.w, self.h);
        // depth per px
        let z: Vec<f32> = (0..w * h).map(|i| {
            let o = self.oid[i];
            if o == NONE { return f32::MIN; }
            let ob = &self.objs[o as usize].0;
            self.obj_z(ob, (i / w) as f32) + if ob.floor { 0.0 } else { self.zoff[i] }
        }).collect();
        self.gather_lights(&z);
        let me = &self;
        let lin = |c: Rgb| [color::to_lin(c[0]), color::to_lin(c[1]), color::to_lin(c[2])];
        let fams: Vec<[f32; 3]> = me.setup.families.iter().map(|c| { let l = lin(*c); let m = l[0].max(l[1]).max(l[2]).max(1e-4); [l[0] / m, l[1] / m, l[2] / m] }).collect();
        let nf = fams.len().max(1);
        let sd = me.look.sky_dir;
        let sl = (sd[0] * sd[0] + sd[1] * sd[1] + sd[2] * sd[2]).sqrt().max(1e-6);
        let sky = [sd[0] / sl, sd[1] / sl, sd[2] / sl];
        // kinds: 0 lit, 1 not lit (emitter, unlit, fixed), 2 empty
        // 1. light: per px a value, and the light colours that make it up
        let lit: Vec<(f32, u8, u8, u8, f32)> = (0..w * h).into_par_iter().map(|i| {
            let m = me.mat[i];
            if m == NONE { return (0.0, 2, 0, 0, 0.0); }
            let mat = me.setup.mat(m);
            if me.fix[i] != 255 || mat.opts.emit.is_some() || mat.opts.unlit { return (0.0, 1, 0, 0, 0.0); }
            let nr = me.nrm[i];
            let mut nv = [nr[0] as f32 / 127.0, nr[1] as f32 / 127.0, nr[2] as f32 / 127.0];
            let (xi, yi) = (i % w, i / w);
            let (x, y) = (xi as f32 + 0.5, yi as f32 + 0.5);
            // a silhouette edge turns outward: lights behind or beside catch it (rim light)
            if me.look.rim > 0.0 {
                let mut out = [0f32; 2];
                for (ax, ay) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let (nx, ny) = (xi as i32 + ax, yi as i32 + ay);
                    if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { continue; }
                    let j = ny as usize * w + nx as usize;
                    if me.oid[j] != me.oid[i] && (me.oid[j] == NONE || z[j] < z[i] - 1.0) { out[0] += ax as f32; out[1] -= ay as f32; }
                }
                if out[0] != 0.0 || out[1] != 0.0 {
                    let l = out[0].hypot(out[1]);
                    let r = me.look.rim;
                    nv = [nv[0] * 0.35 + out[0] / l * r, nv[1] * 0.35 + out[1] / l * r, nv[2] * 0.35 - 0.25 * r];
                    let ln = (nv[0] * nv[0] + nv[1] * nv[1] + nv[2] * nv[2]).sqrt().max(1e-4);
                    nv = [nv[0] / ln, nv[1] / ln, nv[2] / ln];
                }
            }
            // sky light: by facing, minus contact and traced sky shadow
            let occ = {
                let r = me.look.contact_reach;
                let (mut hit, mut all) = (0.0, 0.0);
                for (ax, ay, wt) in [(0.0, -1.0, 1.0), (-0.7, -0.7, 0.8), (0.7, -0.7, 0.8), (-1.0, 0.0, 0.5), (1.0, 0.0, 0.5)] {
                    for s in [0.34f32, 0.67, 1.0] {
                        let (qx, qy) = (xi as i32 + (ax * r * s).round() as i32, yi as i32 + (ay * r * s).round() as i32);
                        all += wt;
                        if qx < 0 || qy < 0 || qx as usize >= w || qy as usize >= h { continue; }
                        let j = qy as usize * w + qx as usize;
                        let oj = me.oid[j];
                        if oj == NONE || oj == me.oid[i] { continue; }
                        let ob = &me.objs[oj as usize].0;
                        // nearer things press on it from any side; on its own depth only what sits straight above
                        let near = z[j] > z[i] + 1.0 || ((z[j] - z[i]).abs() <= 1.0 && ax == 0.0);
                        if near && ob.cast && !ob.floor && me.emissive(j).is_none() && !me.setup.mat(me.mat[j]).opts.unlit { hit += wt / s; }
                    }
                }
                (hit / all).min(1.0)
            };
            let facing = (nv[0] * sky[0] + nv[1] * sky[1] + nv[2] * sky[2]).max(0.0);
            let mut amb = me.look.ambient * (0.15 + 0.85 * facing) * (1.0 - me.look.contact * occ);
            if me.look.sky_reach > 0.0 && facing > 0.0 {
                let r = me.look.sky_reach;
                let hz = sky[1].abs().max(0.2);
                let (lx, ly, lz) = (x + sky[0] / hz * r, y - r, z[i] + sky[2] / hz * r);
                if me.occluded(&z, i, z[i], lx, ly, lz, NONE) { amb *= 1.0 - me.look.contact; }
            }
            let mut per = vec![0f32; nf];
            if let Some(a) = me.look.ambient_family { per[a] += amb; }
            let mut v = amb;
            let shine = mat.opts.shine;
            for l in me.lights.iter() {
                if l.src == me.oid[i] { continue; }
                let lv = [l.x - x, y - l.y, l.z - z[i]];
                let d = (lv[0] * lv[0] + lv[1] * lv[1] + lv[2] * lv[2]).sqrt().max(1.0);
                if d > l.reach { continue; }
                let ndl = (nv[0] * lv[0] + nv[1] * lv[1] + nv[2] * lv[2]) / d;
                if ndl <= 0.0 { continue; }
                let fall = (1.0 - d / l.reach).powi(2) / (1.0 + (d / (l.reach * 0.45)).powi(2));
                let mut c = l.power * fall * ndl;
                if shine > 0.0 {
                    let rz = 2.0 * ndl * nv[2] - lv[2] / d;
                    c += l.power * fall * shine * rz.max(0.0).powi(12);
                }
                if c < 0.008 { continue; }
                if me.occluded(&z, i, z[i], l.x, l.y, l.z, l.src) { continue; }
                v += c; per[l.family] += c;
            }
            // the two light colours that give most of it, and how they split
            let (mut a, mut b) = (0usize, 0usize);
            for k in 0..nf { if per[k] > per[a] { a = k; } }
            for k in 0..nf { if k != a && (b == a || per[k] > per[b]) { b = k; } }
            let split = if per[a] + per[b] > 1e-4 && a != b { per[b] / (per[a] + per[b]) } else { 0.0 };
            (v, 0, a as u8, b as u8, split)
        }).collect();
        // 1a. value → a ramp step: flat areas of one step
        let mut step: Vec<i8> = (0..w * h).map(|i| {
            let m = self.mat[i];
            if m == NONE { return 0; }
            let mat = self.setup.mat(m);
            let n = mat.cols.len() as i32;
            if self.fix[i] != 255 { return self.fix[i] as i8; }
            if mat.opts.emit.is_some() { return (n - 1) as i8; }
            let o = &self.objs[self.oid[i] as usize];
            let tex = texture_step(mat.opts.texture, (i % w) as i32 - o.1[0], (i / w) as i32 - o.1[1], self.oid[i] as u32 * 31 + m as u32);
            if mat.opts.unlit { return (self.pat[i] as i32 + tex as i32).clamp(0, n - 1) as i8; }
            ((lit[i].0 * (n - 1) as f32 + self.pat[i] as f32 + tex as f32).round() as i32).clamp(0, n - 1) as i8
        }).collect();
        // emitters: the core at the top step, the edge one below
        for i in 0..w * h {
            if self.emissive(i).is_none() || self.fix[i] != 255 { continue; }
            let (x, y) = (i % w, i / w);
            let inner = [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].iter().all(|(ax, ay)| {
                let (nx, ny) = (x as i32 + ax, y as i32 + ay);
                nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && self.mat[ny as usize * w + nx as usize] == self.mat[i]
            });
            if !inner { step[i] = (step[i] - 1).max(0); }
        }
        let same = |i: usize, j: usize| self.oid[j] == self.oid[i] && lit[j].1 == 0 && self.pat[j] == self.pat[i];
        let nb = |i: usize| { let (x, y) = ((i % w) as i32, (i / w) as i32); [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)].map(move |(ax, ay)| { let (nx, ny) = (x + ax, y + ay); if nx < 0 || ny < 0 || nx as usize >= w || ny as usize >= h { None } else { Some(ny as usize * w + nx as usize) } }) };
        // 1b. the border row between two steps on one surface takes the brighter step in 2 px dither cells
        if self.look.soft > 0.0 {
            let src = step.clone();
            for i in 0..w * h {
                if lit[i].1 != 0 { continue; }
                if nb(i).iter().flatten().any(|&j| same(i, j) && src[j] == src[i] + 1) && bayer(i % w, i / w) < self.look.soft.min(1.0) { step[i] += 1; }
            }
        }
        // 1c. a fold between two faces of one object: the face turned more to the sky catches a one-step bevel
        {
            let face = |i: usize| { let n = self.nrm[i]; (n[0] as f32 * sky[0] + n[1] as f32 * sky[1] + n[2] as f32 * sky[2]) / 127.0 };
            let src = step.clone();
            for i in 0..w * h {
                if lit[i].1 != 0 { continue; }
                let n0 = self.nrm[i];
                let fold = nb(i).iter().flatten().any(|&j| {
                    if self.oid[j] != self.oid[i] || lit[j].1 != 0 { return false; }
                    let n1 = self.nrm[j];
                    let dot = (n0[0] as f32 * n1[0] as f32 + n0[1] as f32 * n1[1] as f32 + n0[2] as f32 * n1[2] as f32) / (127.0 * 127.0);
                    dot < 0.75 && face(i) > face(j) + 0.1
                });
                if fold { let n = self.setup.mat(self.mat[i]).cols.len() as i8; step[i] = (src[i] + 1).min(n - 1); }
            }
        }
        // 2. glow: rings around emissive px raise the steps of what they cover, in the emitter's colour
        let mut gfam: Vec<i16> = vec![-1; w * h];
        {
            let mut dist = vec![u8::MAX; w * h];
            let mut fam = vec![0u8; w * h];
            let mut reach = vec![0u8; w * h];
            let mut frontier: Vec<usize> = vec![];
            for i in 0..w * h { if let Some(e) = self.emissive(i) { if e.glow > 0 { dist[i] = 0; fam[i] = e.family as u8; reach[i] = e.glow; frontier.push(i); } } }
            for r in 1..=3u8 {
                let mut next = vec![];
                for &i in &frontier {
                    if reach[i] < r { continue; }
                    for j in nb(i).into_iter().flatten() {
                        if dist[j] <= r { continue; }
                        dist[j] = r; fam[j] = fam[i]; reach[j] = reach[i]; next.push(j);
                    }
                }
                frontier = next;
            }
            for i in 0..w * h {
                let d = dist[i];
                if d == 0 || d == u8::MAX || self.mat[i] == NONE || self.emissive(i).is_some() { continue; }
                let n = self.setup.mat(self.mat[i]).cols.len() as i8;
                let (add, chance) = match d { 1 => (2, 1.0), 2 => (1, 0.75), _ => (1, 0.35) };
                if bayer(i % w, i / w) < chance { step[i] = (step[i] + add).min(n - 1); gfam[i] = fam[i] as i16; }
            }
        }
        // 3. selective outline: one step darker where an outlined object meets something farther or nothing
        for i in 0..w * h {
            let m = self.mat[i];
            if m == NONE || !self.setup.mat(m).opts.outline || self.fix[i] != 255 { continue; }
            if nb(i).iter().flatten().any(|&j| self.oid[j] != self.oid[i] && (self.oid[j] == NONE || z[j] < z[i] - 1.0)) { step[i] = (step[i] - 1).max(0); }
        }
        // 4. colour: the step's colour, bent by the light colours that reach it, then air and nearness
        let tint = self.setup.tint;
        let ms = self.look.mix_steps.max(1) as f32;
        let mut rgb: Vec<Rgb> = (0..w * h).into_par_iter().map(|i| {
            let m = self.mat[i];
            if m == NONE { return [0, 0, 0]; }
            let mat = self.setup.mat(m);
            let base = mat.cols[(step[i].max(0) as usize).min(mat.cols.len() - 1)];
            let mut c = base;
            if lit[i].1 == 0 || gfam[i] >= 0 {
                let light = if gfam[i] >= 0 { fams[gfam[i] as usize] } else {
                    let (a, b, s) = (lit[i].2 as usize, lit[i].3 as usize, lit[i].4);
                    let sq = ((s * ms).round() / ms).clamp(0.0, 1.0);
                    let (fa, fb) = (fams.get(a).copied().unwrap_or([1.0; 3]), fams.get(b).copied().unwrap_or([1.0; 3]));
                    [fa[0] + (fb[0] - fa[0]) * sq, fa[1] + (fb[1] - fa[1]) * sq, fa[2] + (fb[2] - fa[2]) * sq]
                };
                if !fams.is_empty() && (lit[i].0 > 0.02 || gfam[i] >= 0) {
                    let bl = lin(base);
                    let mut lab = color::lin_to_lab(bl[0] * light[0], bl[1] * light[1], bl[2] * light[2]);
                    lab[0] = color::lab(base)[0];
                    c = color::mix(base, color::rgb(lab), tint);
                }
            }
            let zi = z[i];
            // the air: not on unlit things (a sky already is the air's colour)
            if let (Some(hz), false) = (self.look.haze, mat.opts.unlit) {
                let k = ((hz.from - zi) / (hz.from - hz.to)).clamp(0.0, 1.0);
                let lv = hz.levels.max(1) as f32;
                let mut q = (k * lv).round() / lv * hz.max;
                if self.emissive(i).is_some() { q *= 0.5; }   // lights pierce the air
                if q > 0.0 { c = color::mix(c, hz.colour, q); }
            }
            if let Some((from, to, amt)) = self.look.near {
                let k = ((zi - from) / (to - from)).clamp(0.0, 1.0);
                let q = (k * 3.0).round() / 3.0 * amt;
                if q > 0.0 && self.emissive(i).is_none() { let mut l = color::lab(c); l[0] *= 1.0 - q; c = color::rgb(l); }
            }
            c
        }).collect();
        // 5. reflection: an upward face with gloss shows what stands above its mirror line, dithered by its share
        {
            let src = rgb.clone();
            let amp = self.look.ripple;
            let ph = self.look.ripple_phase * std::f32::consts::TAU;
            for i in 0..w * h {
                let m = self.mat[i];
                if m == NONE || self.nrm[i][1] < 40 { continue; }
                let g = if self.gloss[i] != 255 { self.gloss[i] as f32 / 100.0 } else { self.setup.mat(m).opts.reflect };
                if g <= 0.0 { continue; }
                let (x, y) = ((i % w) as i32, (i / w) as i32);
                let ob = &self.objs[self.oid[i] as usize];
                let line = ob.1[1];   // the surface's own top edge mirrors what has no ground of its own
                let xr = (x + ((((y / 2) as f32) * 0.9 + ph).sin() * amp).round() as i32).clamp(0, w as i32 - 1);
                let mut found = None;
                for ys in (0..y).rev() {
                    let j = ys as usize * w + xr as usize;
                    let o = self.oid[j];
                    if o == NONE || o == self.oid[i] { continue; }
                    let oo = &self.objs[o as usize].0;
                    if oo.floor || (oo.floats.is_some() && !oo.cast) { continue; }   // particles (rain) leave no reflection
                    let mline = oo.ground.unwrap_or(line);
                    if 2 * mline - y == ys { found = Some(j); break; }
                    if 2 * mline - y > ys + 1 { continue; }
                }
                if let Some(j) = found {
                    // a mirror share blends; the palette fit turns the blend into flat clusters
                    let mut l = color::lab(src[j]);
                    l[0] *= 0.85;
                    rgb[i] = color::mix(src[i], color::rgb(l), g * 0.85);
                }
            }
        }
        let keep: Vec<bool> = (0..w * h).map(|i| {
            let o = self.oid[i];
            if o == NONE { return false; }
            let ob = &self.objs[o as usize].0;
            self.emissive(i).is_some() || self.fix[i] != 255 || (ob.floats.is_some() && !ob.cast)
        }).collect();
        let layer: Vec<u16> = (0..w * h).map(|i| { let o = self.oid[i]; if o == NONE { NONE } else { self.objs[o as usize].0.layer } }).collect();
        let names = self.objs.iter().map(|o| o.0.name).collect();
        Shot { rgb, keep, layer, oid: self.oid.clone(), names }
    }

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

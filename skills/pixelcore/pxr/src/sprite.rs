//! Sprites: in-engine drawings held as values. A sprite is a grid of cells per animation frame; each cell is a
//! material, a step offset, a surface direction, a depth and a gloss. No light is baked in: drawn into a frame,
//! every cell is lit, shadowed, tinted, hazed and reflected by the same math as any other pixel. A grid can be
//! generated in code (`Sprite::build`) or written as ASCII (`Sprite::ascii`, one character per cell via a legend).
use crate::frame::{Form, Frame, Obj, Px};
use crate::setup::MatId;

/// one cell of a sprite
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub mat: MatId,
    /// ramp step offset: −1 a darker mark (a seam, an eye socket), +1 a lighter one
    pub step: i8,
    /// which way it faces (x right, y up, z toward the viewer); None: derived from the sprite's `Relief`
    pub normal: Option<[f32; 3]>,
    /// how far it stands out toward the viewer from the sprite's base depth (a nose, a raised panel), depth units
    pub depth: f32,
    /// mirror share 0–100 on an upward face; 255 the material's own
    pub gloss: u8,
}
impl Cell {
    /// a plain cell of a material: direction from the relief, no offset, the material's gloss
    pub const fn of(mat: MatId) -> Self { Cell { mat, step: 0, normal: None, depth: 0.0, gloss: 255 } }
    pub const fn step(mut self, s: i8) -> Self { self.step = s; self }
    pub const fn facing(mut self, n: [f32; 3]) -> Self { self.normal = Some(n); self }
    pub const fn depth(mut self, d: f32) -> Self { self.depth = d; self }
    pub const fn gloss(mut self, g: u8) -> Self { self.gloss = g; self }
}

/// how cells without their own direction face
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Relief {
    /// every cell faces the viewer
    Flat,
    /// cells turn outward near the silhouette's edge, like a rounded body; `depth` px of bulge
    Round { depth: f32 },
}

#[derive(Clone, Debug)]
pub struct Sprite {
    pub w: usize,
    pub h: usize,
    /// one grid per animation frame
    pub frames: Vec<Vec<Option<Cell>>>,
    pub relief: Relief,
}

impl Sprite {
    /// generated in code: `cell(x, y, frame)` gives each cell (None: empty)
    pub fn build(w: usize, h: usize, frames: usize, relief: Relief, cell: impl Fn(usize, usize, usize) -> Option<Cell>) -> Self {
        Sprite { w, h, frames: (0..frames.max(1)).map(|k| (0..w * h).map(|i| cell(i % w, i / w, k)).collect()).collect(), relief }
    }
    /// written as ASCII: each frame is rows; `legend` maps a character to a cell; '.' and ' ' are empty
    pub fn ascii(frames: &[&[&str]], legend: &[(char, Cell)], relief: Relief) -> Self {
        let h = frames[0].len();
        let w = frames[0].iter().map(|r| r.chars().count()).max().unwrap_or(0);
        let grids = frames.iter().map(|rows| {
            assert_eq!(rows.len(), h, "every sprite frame has the same height");
            let mut g = vec![None; w * h];
            for (y, r) in rows.iter().enumerate() {
                for (x, ch) in r.chars().enumerate() {
                    if ch == '.' || ch == ' ' { continue; }
                    g[y * w + x] = Some(legend.iter().find(|(c, _)| *c == ch).unwrap_or_else(|| panic!("sprite: '{ch}' is not in the legend")).1);
                }
            }
            g
        }).collect();
        Sprite { w, h, frames: grids, relief }
    }
    /// the same drawing in other materials (a variant: another coat colour, a rusted copy)
    pub fn remap(&self, map: &[(MatId, MatId)]) -> Self {
        let mut s = self.clone();
        for g in &mut s.frames { for c in g.iter_mut().flatten() { if let Some((_, to)) = map.iter().find(|(from, _)| *from == c.mat) { c.mat = *to; } } }
        s
    }
}

impl<'s> Frame<'s> {
    /// draw frame `frame` (wraps) of a sprite with its top-left at (x, y), mirrored when `flip`. Each material
    /// becomes one object named `base.name`, sharing its plane, ground and layer. Returns the object ids.
    pub fn sprite(&mut self, base: Obj, sp: &Sprite, frame: usize, x: i32, y: i32, flip: bool) -> Vec<u16> {
        let g = &sp.frames[frame % sp.frames.len()];
        let (w, h) = (sp.w as i32, sp.h as i32);
        let at = |cx: i32, cy: i32| if cx < 0 || cy < 0 || cx >= w || cy >= h { None } else { g[(cy * w + cx) as usize] };
        let edge = |cx: i32, cy: i32| -> f32 {
            for r in 1..=6 { for (ax, ay) in [(-r, 0), (r, 0), (0, -r), (0, r)] { if at(cx + ax, cy + ay).is_none() { return r as f32 - 1.0; } } }
            6.0
        };
        let mut ids: Vec<(MatId, u16)> = vec![];
        let mut marks: Vec<(u16, i32, i32, Cell)> = vec![];
        for cy in 0..h { for cx in 0..w {
            let Some(cell) = at(cx, cy) else { continue };
            let id = match ids.iter().find(|(m, _)| *m == cell.mat) { Some((_, id)) => *id, None => { let mut o = base; o.mat = cell.mat; let id = self.obj(o); ids.push((cell.mat, id)); id } };
            let n = match (cell.normal, sp.relief) {
                (Some(n), _) => [if flip { -n[0] } else { n[0] }, n[1], n[2]],
                (None, Relief::Flat) => [0.0, 0.0, 1.0],
                (None, Relief::Round { depth }) => {
                    // outward: toward the nearer empty side, more so the closer the edge
                    let gx = at(cx + 1, cy).is_none() as i32 - at(cx - 1, cy).is_none() as i32;
                    let gy = at(cx, cy + 1).is_none() as i32 - at(cx, cy - 1).is_none() as i32;
                    let k = (1.0 - edge(cx, cy) / depth.max(1.0)).clamp(0.0, 0.85);
                    let gx = if flip { -gx } else { gx };
                    let l = ((gx * gx + gy * gy) as f32).sqrt().max(1.0);
                    [gx as f32 / l * k, -(gy as f32) / l * k, (1.0 - k * k).sqrt()]
                }
            };
            let px = if flip { x + w - 1 - cx } else { x + cx };
            self.put(id, px, y + cy, Form::Flat(n));
            marks.push((id, px, y + cy, cell));
        } }
        // step, depth and gloss per cell, on the px the cell landed on
        for &(id, px, py, cell) in &marks {
            let b = self.objs[id as usize].1;
            if b[0] > b[2] { continue; }
            // put shifted by the layer's parallax; find where this cell went
            let o = self.objs[id as usize].0;
            let par = self.layers.get(o.layer as usize).map(|l| l.parallax).unwrap_or(1.0);
            let (sx, sy) = (px + (-self.look.camera.0 * par).round() as i32, py + (-self.look.camera.1 * par).round() as i32);
            if sx < 0 || sy < 0 || sx >= self.w as i32 || sy >= self.h as i32 { continue; }
            let i = sy as usize * self.w + sx as usize;
            if cell.depth != 0.0 { self.zoff[i] = cell.depth; }
            if cell.gloss != 255 { self.gloss[i] = cell.gloss.min(100); }
        }
        for (_, id) in &ids {
            let mine: Vec<(i32, i32, i8)> = marks.iter().filter(|m| m.0 == *id && m.3.step != 0).map(|m| (m.1, m.2, m.3.step)).collect();
            if mine.is_empty() { continue; }
            let o = self.objs[*id as usize].0;
            let par = self.layers.get(o.layer as usize).map(|l| l.parallax).unwrap_or(1.0);
            let (dx, dy) = ((-self.look.camera.0 * par).round() as i32, (-self.look.camera.1 * par).round() as i32);
            self.pattern(*id, |sx, sy, _, _| mine.iter().find(|m| m.0 + dx == sx && m.1 + dy == sy).map(|m| Px::Step(m.2)).unwrap_or(Px::Keep));
        }
        ids.into_iter().map(|(_, id)| id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{color::oklch, setup::{MatOpts, Setup}};
    #[test]
    fn a_sprite_draws_its_cells_and_flips() {
        let mut s = Setup::new();
        let a = s.material("tin", &[oklch(0.3, 0.02, 250.0), oklch(0.6, 0.02, 250.0)], MatOpts::default());
        let b = s.material("glass", &[oklch(0.4, 0.05, 200.0), oklch(0.8, 0.05, 200.0)], MatOpts::default());
        s.finish(0.0);
        let sp = Sprite::ascii(&[&["aab", "a.b"]], &[('a', Cell::of(a)), ('b', Cell::of(b).step(-1).depth(3.0))], Relief::Round { depth: 2.0 });
        let mut f = Frame::new(&s, 8, 8, 0.0, 0);
        let ids = f.sprite(Obj::new("lamp-post", a, 1), &sp, 0, 2, 2, true);
        assert_eq!(ids.len(), 2);
        let glass = f.objs[ids[1] as usize].1;
        assert_eq!((glass[0], glass[2]), (2, 2), "flipped: the glass column is now on the left: {glass:?}");
        assert_eq!(f.zoff[2 * 8 + 2], 3.0, "the cell's depth reaches the depth buffer");
        let built = Sprite::build(2, 2, 1, Relief::Flat, |x, _, _| (x == 0).then(|| Cell::of(a)));
        assert_eq!(built.frames[0].iter().flatten().count(), 2);
    }
}

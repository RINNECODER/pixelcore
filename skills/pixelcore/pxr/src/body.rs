//! Jointed figures. A skeleton posed by angles; limbs are tapered capsules with round normals, the torso a shaped
//! silhouette that turns at its sides, the head a ball, clothes laid per part. Proportions, pose, view and every
//! material are arguments: the scene decides them. A figure drawn another way on purpose is an `Obj::stylised(why)`.
use crate::frame::{Form, Frame, Obj};
use crate::setup::MatId;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Facing { Front, Back, Left, Right }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Head { Hair, Hood, Bare }

/// what the figure wears, by material (the scene's)
#[derive(Clone, Copy)]
pub struct Outfit {
    pub skin: MatId,
    pub hair: MatId,
    pub top: MatId,
    pub bottom: MatId,
    pub shoes: MatId,
    /// coat or dress below the waist, in leg lengths: 0 none, 0.5 to the knee, 1 to the ankle
    pub skirt: f32,
    pub head: Head,
}

/// body proportions
#[derive(Clone, Copy)]
pub struct Build {
    /// sole to crown, px
    pub height: f32,
    /// height in head heights: about 7 an adult, 5 a child, 3 a chibi (only when the brief asks for one)
    pub heads: f32,
    /// half the shoulder width, as a share of height
    pub shoulders: f32,
    /// half the hip width, as a share of height
    pub hips: f32,
    /// limb thickness, 1 average
    pub girth: f32,
}

/// joint angles in degrees: 0 hangs straight down; + swings toward screen right in a front or back view, forward
/// in a side view. Index 0 is the limb on screen left (front/back) or the far limb (side).
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub thigh: [f32; 2],
    /// knee bend, 0 straight
    pub knee: [f32; 2],
    pub upper: [f32; 2],
    /// elbow bend, 0 straight
    pub elbow: [f32; 2],
    /// px the whole body sinks (a step's dip)
    pub bob: f32,
    /// px the hem of a skirt or coat swings sideways (wind, a step)
    pub sway: f32,
}
impl Pose {
    pub fn stand() -> Self { Pose { thigh: [-3.0, 3.0], knee: [0.0, 0.0], upper: [-8.0, 8.0], elbow: [8.0, 8.0], bob: 0.0, sway: 0.0 } }
    /// a walk cycle at `phase` 0–1 (drive it with `pxr::phase` so the loop closes); `stride` in degrees
    pub fn walk(phase: f32, stride: f32) -> Self {
        let s = (phase * TAU).sin();
        let c = (phase * TAU).cos();
        Pose {
            thigh: [stride * s, -stride * s],
            knee: [8.0 + stride * 1.2 * (-c).max(0.0), 8.0 + stride * 1.2 * c.max(0.0)],
            upper: [-stride * 0.8 * s, stride * 0.8 * s],
            elbow: [15.0, 15.0],
            bob: (phase * 2.0 * TAU).cos().abs() * -1.0 + 1.0,
            sway: -s,
        }
    }
}

/// where the parts ended up, to attach things (an umbrella in a hand, a hat on a head)
#[derive(Clone, Copy, Debug)]
pub struct Joints { pub hand: [(f32, f32); 2], pub head: (f32, f32), pub crown: f32 }

fn dir(a: f32) -> (f32, f32) { let r = a.to_radians(); (r.sin(), r.cos()) }

impl<'s> Frame<'s> {
    /// a tapered capsule from `a` (radius `ra`) to `b` (radius `rb`), lit as a round limb
    pub fn capsule(&mut self, id: u16, a: (f32, f32), b: (f32, f32), ra: f32, rb: f32) {
        let r = ra.max(rb) + 1.0;
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let l2 = (ex * ex + ey * ey).max(1e-6);
        for y in (a.1.min(b.1) - r).floor() as i32..=(a.1.max(b.1) + r).ceil() as i32 { for x in (a.0.min(b.0) - r).floor() as i32..=(a.0.max(b.0) + r).ceil() as i32 {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let t = (((px - a.0) * ex + (py - a.1) * ey) / l2).clamp(0.0, 1.0);
            let (cx, cy) = (a.0 + ex * t, a.1 + ey * t);
            let rr = (ra + (rb - ra) * t).max(0.5);
            let (dx, dy) = (px - cx, py - cy);
            let d = dx.hypot(dy);
            if d > rr + 0.2 { continue; }
            let k = (d / (rr + 0.2)).min(1.0);
            let s = if d > 1e-4 { k / d } else { 0.0 };
            self.put(id, x, y, Form::Flat([dx * s, -dy * s, (1.0 - k * k).max(0.0).sqrt()]));
        } }
    }
    /// fill a polygon whose px turn toward their row's edges (a torso, a coat: round across, flat down)
    pub fn rounded_poly(&mut self, id: u16, pts: &[(f32, f32)]) {
        let (y0, y1) = pts.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.1), a.1.max(p.1)));
        for y in y0.floor() as i32..=y1.ceil() as i32 {
            let yc = y as f32 + 0.5;
            let mut xs: Vec<f32> = vec![];
            for k in 0..pts.len() { let (a, b) = (pts[k], pts[(k + 1) % pts.len()]); if (a.1 > yc) != (b.1 > yc) { xs.push(a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0)); } }
            xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            for p in xs.chunks(2) {
                if p.len() < 2 { continue; }
                let (mid, half) = ((p[0] + p[1]) / 2.0, ((p[1] - p[0]) / 2.0).max(0.5));
                for x in (p[0] - 0.5).ceil() as i32..=(p[1] - 0.5).floor() as i32 {
                    let nx = ((x as f32 + 0.5 - mid) / half).clamp(-1.0, 1.0);
                    self.put(id, x, y, Form::Flat([nx, 0.0, (1.0 - nx * nx).sqrt()]));
                }
            }
        }
    }

    /// a person: feet centred on `x`, soles on row `ground`. Each material is one object named `base.name`
    /// (so they share the name, plane, ground and support), marked as drawn by `body`.
    pub fn body(&mut self, base: Obj, x: f32, ground: f32, b: &Build, o: &Outfit, facing: Facing, p: &Pose) -> Joints {
        let mk = |f: &mut Self, m: MatId| { let mut ob = base; ob.mat = m; ob.body = true; f.obj(ob) };
        let (skin, hair, top, bottom, shoes) = (mk(self, o.skin), mk(self, o.hair), mk(self, o.top), mk(self, o.bottom), mk(self, o.shoes));
        let h = b.height;
        let side = matches!(facing, Facing::Left | Facing::Right);
        let fx = if facing == Facing::Left { -1.0 } else { 1.0 };   // forward, in a side view
        // proportions from the head count: the head, then shoulder line, torso and legs share what is left
        let hh = 1.0 / b.heads;
        let rest = 1.0 - 1.35 * hh;
        let (torso, legs) = (rest * 0.34, rest * 0.66);
        let y = |frac: f32| ground - frac * h + p.bob;
        let (y_sh, y_hip) = (y(rest), y(legs));
        let y_waist = y_sh + (y_hip - y_sh) * 0.62;
        let g = b.girth * h;
        let rmin = |r: f32| r.max(1.0);
        let (sw, hw) = if side { (b.shoulders * h * 0.3, b.hips * h * 0.45) } else { (b.shoulders * h, b.hips * h) };
        let cx = x;
        let ang = |a: f32| if side { a * fx } else { a };

        // legs: thigh, shin, foot, each a capsule; the side view's far leg goes first
        let mut hands = [(0.0, 0.0); 2];
        let leg = |f: &mut Self, k: usize| {
            let hx = if side { cx + fx * (k as f32 - 0.5) * 0.02 * h } else { cx + (k as f32 * 2.0 - 1.0) * hw * 0.5 };
            let hip = (hx, y_hip);
            let (tx, ty) = dir(ang(p.thigh[k]));
            let kn = (hip.0 + tx * legs * 0.49 * h, hip.1 + ty * legs * 0.49 * h);
            let shin_a = if side { p.thigh[k] - p.knee[k] } else { p.thigh[k] };
            let shin_len = legs * 0.45 * h * if side { 1.0 } else { p.knee[k].to_radians().cos() };
            let (sx, sy) = dir(ang(shin_a));
            let an = (kn.0 + sx * shin_len, kn.1 + sy * shin_len);
            f.capsule(bottom, hip, kn, rmin(0.05 * g), rmin(0.036 * g));
            f.capsule(bottom, kn, an, rmin(0.036 * g), rmin(0.026 * g));
            // the foot: forward in a side view, a short block under the ankle face-on
            let foot = if side { (an.0 + fx * 0.07 * h, an.1 + 0.02 * h) } else { (an.0 + (k as f32 * 2.0 - 1.0) * 0.012 * h, an.1 + 0.025 * h) };
            f.capsule(shoes, an, foot, rmin(0.026 * g), rmin(0.022 * g));
        };
        let arm = |f: &mut Self, k: usize, hands: &mut [(f32, f32); 2]| {
            let s = if side { (cx + fx * (k as f32 - 0.5) * 0.03 * h, y_sh + 0.02 * h) } else { (cx + (k as f32 * 2.0 - 1.0) * (sw - 0.03 * g), y_sh + 0.02 * h) };
            let (ux, uy) = dir(ang(p.upper[k]));
            let el = (s.0 + ux * torso * 0.65 * h, s.1 + uy * torso * 0.65 * h);
            // the elbow bends forward in a side view, inward face-on
            let fa = if side { p.upper[k] + p.elbow[k] } else { p.upper[k] + (1.0 - k as f32 * 2.0) * p.elbow[k] };
            let (fx_, fy_) = dir(ang(fa));
            let wr = (el.0 + fx_ * torso * 0.56 * h, el.1 + fy_ * torso * 0.56 * h);
            f.capsule(top, s, el, rmin(0.032 * g), rmin(0.027 * g));
            f.capsule(top, el, wr, rmin(0.027 * g), rmin(0.023 * g));
            let hand = (wr.0 + fx_ * hh * 0.22 * h, wr.1 + fy_ * hh * 0.22 * h);
            f.capsule(skin, wr, hand, rmin(0.02 * g), rmin(0.022 * g));
            hands[k] = hand;
        };
        let body = |f: &mut Self| {
            let pts: Vec<(f32, f32)> = if side {
                let (front, back) = (fx * 0.05 * h, -fx * 0.045 * h);
                vec![(cx + back * 0.6, y_sh - 0.015 * h), (cx + front * 0.7, y_sh - 0.01 * h), (cx + front, y_sh + 0.05 * h), (cx + front * 0.75, y_waist),
                     (cx + front * 0.9, y_hip + 0.02 * h), (cx + back * 1.1, y_hip + 0.03 * h), (cx + back * 0.8, y_waist), (cx + back, y_sh + 0.04 * h)]
            } else {
                vec![(cx - sw * 0.7, y_sh - 0.018 * h), (cx + sw * 0.7, y_sh - 0.018 * h), (cx + sw, y_sh + 0.02 * h), (cx + sw * 0.72, y_waist),
                     (cx + hw, y_hip), (cx + hw * 0.85, y_hip + 0.045 * h), (cx - hw * 0.85, y_hip + 0.045 * h), (cx - hw, y_hip), (cx - sw * 0.72, y_waist), (cx - sw, y_sh + 0.02 * h)]
            };
            f.rounded_poly(top, &pts);
            if o.skirt > 0.0 {
                let hem = y_hip + o.skirt * legs * h;
                let wide = if side { 0.06 * h } else { hw * 1.2 };
                let pts = if side {
                    vec![(cx - fx * 0.045 * h, y_waist), (cx + fx * 0.045 * h, y_waist), (cx + fx * wide + p.sway, hem), (cx - fx * wide * 0.9 + p.sway, hem)]
                } else {
                    vec![(cx - sw * 0.72, y_waist), (cx + sw * 0.72, y_waist), (cx + wide + p.sway, hem), (cx - wide + p.sway, hem)]
                };
                f.rounded_poly(top, &pts);
            }
        };
        if side {
            arm(self, 0, &mut hands); leg(self, 0); body(self); leg(self, 1);
        } else {
            leg(self, 0); leg(self, 1); body(self);
        }
        // neck and head
        let (hr, hy) = (hh * h * 0.5, y(1.0 - hh * 0.5));
        let hx = cx + if side { fx * 0.01 * h } else { 0.0 };
        self.capsule(skin, (hx, y_sh + 0.01 * h), (hx, hy + hr * 0.6), rmin(0.022 * g), rmin(0.022 * g));
        let (rx, ry) = (hr * 0.82, hr);
        let head_px: Vec<(i32, i32, f32, f32)> = {
            let mut v = vec![];
            let grow = if o.head == Head::Hood { 1.0 } else { 0.0 };
            for yy in (hy - ry - grow).floor() as i32..=(hy + ry + grow).ceil() as i32 { for xx in (hx - rx - grow).floor() as i32..=(hx + rx + grow).ceil() as i32 {
                let (dx, dy) = ((xx as f32 + 0.5 - hx) / (rx + grow), (yy as f32 + 0.5 - hy) / (ry + grow));
                if dx * dx + dy * dy <= 1.0 { v.push((xx, yy, dx, dy)); }
            } }
            v
        };
        for (xx, yy, dx, dy) in head_px {
            // which material each px of the head is: the face where the view shows it, hair or hood elsewhere
            let face = match facing {
                Facing::Back => false,
                Facing::Front => dy > -0.35 && (o.head != Head::Hood || dx * dx + (dy - 0.1) * (dy - 0.1) < 0.45),
                _ => dx * fx > -0.1 && dy > -0.4 && (o.head != Head::Hood || dx * fx > 0.15),
            };
            let m = match (face, o.head) { (true, _) => skin, (false, Head::Bare) => skin, (false, Head::Hair) => hair, (false, Head::Hood) => top };
            let z = (1.0 - dx * dx - dy * dy).max(0.0).sqrt();
            self.put(m, xx, yy, Form::Flat([dx, -dy, z]));
        }
        if side { arm(self, 1, &mut hands); } else { arm(self, 0, &mut hands); arm(self, 1, &mut hands); }
        Joints { hand: hands, head: (hx, hy), crown: hy - ry }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{color::oklch, setup::{MatOpts, Setup}};
    #[test]
    fn a_figure_stands_on_its_ground_with_a_head_above_its_shoulders() {
        let mut s = Setup::new();
        let m = s.material("cloth", &[oklch(0.3, 0.02, 250.0), oklch(0.6, 0.02, 250.0)], MatOpts::default());
        s.finish(0.0);
        let mut f = Frame::new(&s, 80, 80, 0.0, 0);
        let o = Outfit { skin: m, hair: m, top: m, bottom: m, shoes: m, skirt: 0.0, head: Head::Hair };
        let b = Build { height: 60.0, heads: 7.0, shoulders: 0.11, hips: 0.095, girth: 1.0 };
        let j = f.body(Obj::new("walker", m, 1), 40.0, 70.0, &b, &o, Facing::Front, &Pose::stand());
        assert!((j.crown - 10.0).abs() < 2.0, "crown {}", j.crown);
        assert!(j.hand[0].0 < 40.0 && j.hand[1].0 > 40.0, "hands {:?}", j.hand);
        let held: Vec<usize> = f.objs.iter().map(|(_, b)| b[3]).filter(|&y| y > -1).map(|y| y as usize).collect();
        assert!(held.iter().any(|&y| y >= 69 && y <= 72), "something reaches the ground: {held:?}");
        assert!(f.objs.iter().all(|(o, _)| o.body));
        assert!(f.unjointed_people().is_empty());
    }
}

//! pxr — hand-pixeled 16-bit scenes with computed light. See README.md for the rules a scene follows.
pub mod body;
pub mod color;
pub mod detail;
pub mod frame;
pub mod setup;
pub mod sprite;

pub use body::{Build, Facing, Head, Joints, Outfit, Pose};
pub use color::{hex, mix, oklch, ramp, Rgb};
pub use detail::{noise, Texture};
pub use frame::{Form, Frame, Haze, Layer, Light, Look, Obj, Px, Shot, FRONT, LEFT, RIGHT, TOP, UNDER};
pub use setup::{Emit, MatId, MatOpts, Setup};
pub use sprite::{Cell, Relief, Sprite};

use rayon::prelude::*;
use std::collections::HashMap;
use std::io::Write;
use std::time::Instant;

pub struct Config { pub w: usize, pub h: usize, pub fps: usize, pub seconds: usize }

/// shared by scenes: seeded, so a layout never changes between runs
pub struct Rng(u32);
impl Rng {
    pub fn new(seed: u32) -> Self { Rng(seed) }
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = (self.0 ^ (self.0 >> 15)).wrapping_mul(1 | self.0);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        (t ^ (t >> 14)) as f32 / 4_294_967_296.0
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.next() }
}
/// a whole number of cycles per loop, as a 0–1 phase: motion built on it closes
pub fn phase(t: f32, seconds: usize, cycles: u32) -> f32 { (t / seconds as f32 * cycles as f32).fract() }

/// one palette for the whole loop: the colours the frames use, reduced to `max` by k-means in OKLab
/// (seeded with the most used colour, then each next seed the farthest from all seeds, so rare accents survive)
pub fn fit_palette(frames: &[&[Rgb]], max: usize) -> Vec<Rgb> {
    let mut count: HashMap<Rgb, u32> = HashMap::new();
    for f in frames { for c in f.iter() { *count.entry(*c).or_default() += 1; } }
    let mut pts: Vec<(Rgb, [f32; 3], f32)> = count.into_iter().map(|(c, n)| (c, color::lab(c), (n as f32).sqrt())).collect();
    pts.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap().then(a.0.cmp(&b.0)));
    if pts.len() <= max { return pts.into_iter().map(|p| p.0).collect(); }
    let mut cen: Vec<[f32; 3]> = vec![pts[0].1];
    let mut near: Vec<f32> = pts.iter().map(|p| color::dist(p.1, cen[0])).collect();
    while cen.len() < max {
        let (k, _) = near.iter().enumerate().fold((0, -1.0), |a, (i, d)| if *d > a.1 { (i, *d) } else { a });
        cen.push(pts[k].1);
        for (i, p) in pts.iter().enumerate() { near[i] = near[i].min(color::dist(p.1, pts[k].1)); }
    }
    for _ in 0..6 {
        let assign: Vec<usize> = pts.par_iter().map(|p| (0..cen.len()).min_by(|&a, &b| color::dist(p.1, cen[a]).partial_cmp(&color::dist(p.1, cen[b])).unwrap()).unwrap()).collect();
        let mut sum = vec![[0f32; 4]; cen.len()];
        for (p, &a) in pts.iter().zip(&assign) { for k in 0..3 { sum[a][k] += p.1[k] * p.2; } sum[a][3] += p.2; }
        for (c, s) in cen.iter_mut().zip(&sum) { if s[3] > 0.0 { *c = [s[0] / s[3], s[1] / s[3], s[2] / s[3]]; } }
    }
    let mut pal: Vec<Rgb> = cen.iter().map(|c| color::rgb(*c)).collect();
    pal.sort(); pal.dedup();
    pal
}
/// a frame as palette indices, with lone px (not lights, particles or fixed marks) merged into their nearest neighbour;
/// returns the share of lone px left
pub fn index_frame(shot: &Shot, pal: &[Rgb], lab: &[[f32; 3]], w: usize, h: usize, cache: &mut HashMap<Rgb, u8>) -> (Vec<u8>, f32) {
    let mut idx: Vec<u8> = shot.rgb.iter().map(|c| *cache.entry(*c).or_insert_with(|| {
        let l = color::lab(*c);
        (0..pal.len()).min_by(|&a, &b| color::dist(l, lab[a]).partial_cmp(&color::dist(l, lab[b])).unwrap()).unwrap() as u8
    })).collect();
    let src = idx.clone();
    for y in 1..h - 1 { for x in 1..w - 1 {
        let i = y * w + x;
        if shot.keep[i] { continue; }
        let nb = [i - 1, i + 1, i - w, i + w];
        if nb.iter().any(|&j| src[j] == src[i]) { continue; }
        let me = lab[src[i] as usize];
        let j = *nb.iter().min_by(|&&a, &&b| color::dist(me, lab[src[a] as usize]).partial_cmp(&color::dist(me, lab[src[b] as usize])).unwrap()).unwrap();
        idx[i] = src[j];
    } }
    let mut lone = 0usize;
    for y in 1..h - 1 { for x in 1..w - 1 {
        let i = y * w + x;
        let c = idx[i];
        if shot.keep[i] || idx[i - 1] == c || idx[i + 1] == c || idx[i - w] == c || idx[i + w] == c { continue; }
        lone += 1;
    } }
    (idx, lone as f32 / (w * h) as f32)
}

/// temporal consistency: on a px that the same object holds through the window, a colour that appears for 1 or 2
/// frames and then gives way to the colour it interrupted is a pop, not motion: it takes the surrounding colour.
/// Lights, particles and fixed marks keep theirs. Circular over the loop, so the loop still closes.
pub fn stabilise(frames: &mut [Vec<u8>], shots: &[Shot]) -> usize {
    let nf = frames.len();
    if nf < 4 { return 0; }
    let n = frames[0].len();
    let name = |k: usize, i: usize| { let o = shots[k].oid[i]; if o == frame::NONE { "" } else { shots[k].names[o as usize] } };
    let src: Vec<Vec<u8>> = frames.to_vec();
    let mut fixed = 0;
    for k in 0..nf {
        let (p, q, q2) = ((k + nf - 1) % nf, (k + 1) % nf, (k + 2) % nf);
        for i in 0..n {
            if shots[k].keep[i] { continue; }
            let id = name(k, i);
            if id.is_empty() || name(p, i) != id || name(q, i) != id { continue; }
            let (a, b, c) = (src[p][i], src[k][i], src[q][i]);
            if b == a { continue; }
            // a 1-frame pop: before and after agree
            if a == c { frames[k][i] = a; fixed += 1; continue; }
            // a 2-frame pop: this and the next differ from the frames either side, which agree
            if name(q2, i) == id && src[q2][i] == a && !shots[q].keep[i] { frames[k][i] = a; frames[q][i] = a; fixed += 2; }
        }
    }
    fixed
}

fn rgb_of(pal: &[Rgb], idx: &[u8], scale: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * scale * scale * 3];
    for y in 0..h * scale { for x in 0..w * scale { let c = pal[idx[(y / scale) * w + x / scale] as usize]; let o = (y * w * scale + x) * 3; out[o..o + 3].copy_from_slice(&c); } }
    out
}

/// render a scene: checks, then frame 0 as PNG (and one transparent PNG per layer when there are layers), and unless
/// --still, the loop as GIF (exact palette) and MP4 (ffmpeg)
///   cargo run --release --example <scene> -- [--out base] [--still] [--scale 4]
pub fn run<F: Fn(&mut Frame) + Sync>(cfg: Config, setup: &Setup, scene: F) {
    let args: Vec<String> = std::env::args().collect();
    let opt = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let out = opt("--out").unwrap_or_else(|| "out/scene".into());
    let scale: usize = opt("--scale").and_then(|s| s.parse().ok()).unwrap_or(4);   // whole-number upscale for every file
    let still = args.iter().any(|a| a == "--still");
    if let Some(d) = std::path::Path::new(&out).parent() { std::fs::create_dir_all(d).ok(); }
    let nf = cfg.fps * cfg.seconds;
    let build = |f: usize| { let mut fr = Frame::new(setup, cfg.w, cfg.h, f as f32 / cfg.fps as f32, f); scene(&mut fr); fr };
    let mut fails: Vec<String> = vec![];
    let f0 = build(0);
    for name in f0.unjointed_people() { fails.push(format!("people: \"{name}\" is a person drawn without pxr::body: draw it with Frame::body, or mark it .stylised(\"why\") if the brief wants another kind of figure")); }
    for name in f0.unsupported() { fails.push(format!("support: \"{name}\" touches nothing: connect it, or mark it .floats(\"why\")")); }
    let layers: Vec<Layer> = f0.layers.clone();
    let names0: Vec<&'static str> = f0.objs.iter().map(|o| o.0.name).collect();
    let t0 = Instant::now();
    let shots: Vec<Shot> = if still { vec![f0.render()] } else { (0..nf).into_par_iter().map(|f| build(f).render()).collect() };
    let ms = t0.elapsed().as_secs_f32() * 1000.0;
    // one palette for the whole loop, fitted to frames spread through it
    let every = (shots.len() / 12).max(1);
    let sample: Vec<&[Rgb]> = shots.iter().step_by(every).map(|s| s.rgb.as_slice()).collect();
    let pal = fit_palette(&sample, setup.max_colours.min(256));
    let lab: Vec<[f32; 3]> = pal.iter().map(|c| color::lab(*c)).collect();
    let mut cache = HashMap::new();
    let mut frames: Vec<Vec<u8>> = vec![];
    let mut lone0 = 0.0;
    for (k, s) in shots.iter().enumerate() { let (idx, lone) = index_frame(s, &pal, &lab, cfg.w, cfg.h, &mut cache); if k == 0 { lone0 = lone; } frames.push(idx); }
    println!("{} frame(s) {}×{} in {:.0} ms ({:.1} ms/frame on {} threads); palette {} colours", frames.len(), cfg.w, cfg.h, ms, ms / frames.len() as f32, rayon::current_num_threads(), pal.len());
    println!("lone px {:.2} % (≤ 1 %; lights, particles and fixed marks not counted)", lone0 * 100.0);
    if lone0 > 0.01 { fails.push(format!("pixels: {:.2} % lone px: marks are clusters of 2 px or more", lone0 * 100.0)); }
    if !still {
        // the loop closes: frame nf (t = one full loop) is frame 0 again
        let (wrap, _) = index_frame(&build(nf).render(), &pal, &lab, cfg.w, cfg.h, &mut cache);
        let diff = wrap.iter().zip(&frames[0]).filter(|(a, b)| a != b).count();
        let steps: Vec<usize> = (0..nf).map(|k| frames[k].iter().zip(&frames[(k + 1) % nf]).filter(|(a, b)| a != b).count()).collect();
        let worst = *steps.iter().max().unwrap();
        println!("loop: seam {} px against the largest step {} px; t = loop gives {} px different from frame 0", steps[nf - 1], worst, diff);
        if diff > 0 { fails.push(format!("loop: the frame one loop later differs from frame 0 by {diff} px: drive motion with pxr::phase(t, seconds, cycles)")); }
        if worst == 0 { fails.push("motion: every frame is the same".into()); }
        let popped = stabilise(&mut frames, &shots);
        println!("consistency: {popped} px pops (1–2 frame flickers on still surfaces) settled");
        // consistency: how often each px changes over the loop, credited to frame 0's object there
        let n = cfg.w * cfg.h;
        let mut changes = vec![0u32; n];
        for k in 0..nf { let (a, b) = (&frames[k], &frames[(k + 1) % nf]); for i in 0..n { if a[i] != b[i] { changes[i] += 1; } } }
        let mut per: HashMap<&str, (u64, u64)> = HashMap::new();
        for i in 0..n {
            let o = shots[0].oid[i];
            let name = if o == frame::NONE { "(empty)" } else { names0[o as usize] };
            let e = per.entry(name).or_default();
            e.0 += changes[i] as u64; e.1 += 1;
        }
        let mut rows: Vec<(&str, f32, u64)> = per.into_iter().map(|(k, (c, p))| (k, c as f32 / p as f32, p)).collect();
        rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        println!("changes per px over the loop ({} frames), by object:", nf);
        for (name, mean, px) in rows.iter().take(14) { println!("  {:>6.1}  {name} ({px} px)", mean); }
        // a heat map: black never changes, white changes every frame
        let mut heat = vec![0u8; cfg.w * scale * cfg.h * scale * 3];
        for y in 0..cfg.h * scale { for x in 0..cfg.w * scale {
            let v = (changes[(y / scale) * cfg.w + x / scale] as f32 / nf as f32 * 255.0).min(255.0) as u8;
            let o = (y * cfg.w * scale + x) * 3;
            heat[o..o + 3].copy_from_slice(&[v, v, v]);
        } }
        let file = std::fs::File::create(format!("{out}.changes.png")).expect("png");
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), (cfg.w * scale) as u32, (cfg.h * scale) as u32);
        e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&heat).unwrap();
    }
    // files
    let save_png = |path: &str, data: &[u8], color: png::ColorType| {
        let file = std::fs::File::create(path).expect("png");
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), (cfg.w * scale) as u32, (cfg.h * scale) as u32);
        e.set_color(color); e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(data).unwrap();
    };
    save_png(&format!("{out}.png"), &rgb_of(&pal, &frames[0], scale, cfg.w, cfg.h), png::ColorType::Rgb);
    // each layer of frame 0 on its own, transparent elsewhere (for compositing or editing apart)
    if layers.len() > 1 {
        for (li, l) in layers.iter().enumerate() {
            let mut rgba = vec![0u8; cfg.w * scale * cfg.h * scale * 4];
            for y in 0..cfg.h * scale { for x in 0..cfg.w * scale {
                let i = (y / scale) * cfg.w + x / scale;
                if shots[0].layer[i] as usize != li { continue; }
                let c = pal[frames[0][i] as usize];
                let o = (y * cfg.w * scale + x) * 4;
                rgba[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            } }
            save_png(&format!("{out}.layer-{li}-{}.png", l.name), &rgba, png::ColorType::Rgba);
        }
    }
    let extra = if layers.len() > 1 { format!(" and {} layer PNGs", layers.len()) } else { String::new() };
    if !still {
        let gs = scale;
        let file = std::fs::File::create(format!("{out}.gif")).expect("gif");
        let gpal: Vec<u8> = pal.iter().flatten().copied().collect();
        let mut enc = gif::Encoder::new(std::io::BufWriter::new(file), (cfg.w * gs) as u16, (cfg.h * gs) as u16, &gpal).unwrap();
        enc.set_repeat(gif::Repeat::Infinite).unwrap();
        let delay = (100.0 / cfg.fps as f32).round() as u16;
        for fr in &frames {
            let mut big = vec![0u8; cfg.w * gs * cfg.h * gs];
            for y in 0..cfg.h * gs { for x in 0..cfg.w * gs { big[y * cfg.w * gs + x] = fr[(y / gs) * cfg.w + x / gs]; } }
            let mut g = gif::Frame::from_indexed_pixels((cfg.w * gs) as u16, (cfg.h * gs) as u16, big, None);
            g.delay = delay;
            enc.write_frame(&g).unwrap();
        }
        drop(enc);
        if let Ok(mut p) = std::process::Command::new("ffmpeg").args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", &format!("{}x{}", cfg.w * scale, cfg.h * scale), "-r", &cfg.fps.to_string(), "-i", "-", "-c:v", "libx264", "-crf", "12", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &format!("{out}.mp4")]).stdin(std::process::Stdio::piped()).spawn() {
            { let s = p.stdin.as_mut().unwrap(); for fr in &frames { s.write_all(&rgb_of(&pal, fr, scale, cfg.w, cfg.h)).unwrap(); } }
            p.wait().ok();
        }
        println!("wrote {out}.png, {out}.gif, {out}.mp4{extra}");
    } else { println!("wrote {out}.png{extra}"); }
    for f in &fails { println!("FAIL  {f}"); }
    if !fails.is_empty() { std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_one_frame_pop_on_a_still_surface_settles_but_motion_stays() {
        let shot = |o: u16| Shot { rgb: vec![[0; 3]; 2], keep: vec![false; 2], layer: vec![0; 2], oid: vec![o, 0], names: vec!["wall", "car"] };
        let shots: Vec<Shot> = (0..6).map(|k| shot(if k == 3 { 1 } else { 0 })).collect();
        // px 0: wall throughout except frame 3 (a car passes): its colour change there is motion
        // px 1: wall throughout, colour 5 pops in frame 1 only
        let mut frames: Vec<Vec<u8>> = vec![vec![1, 2], vec![1, 5], vec![1, 2], vec![9, 2], vec![1, 2], vec![1, 2]];
        stabilise(&mut frames, &shots);
        assert_eq!(frames[1][1], 2, "the pop settles");
        assert_eq!(frames[3][0], 9, "a different object passing is kept");
    }
    #[test]
    fn the_palette_keeps_a_rare_accent() {
        let mut f: Vec<Rgb> = vec![];
        for k in 0..400u32 { f.push([(k % 200) as u8, (k % 200) as u8, (k % 200) as u8]); }
        f.push([255, 0, 128]);
        let pal = fit_palette(&[&f], 16);
        assert!(pal.len() <= 16);
        assert!(pal.iter().any(|c| c[0] > 200 && c[1] < 60), "{pal:?}");
    }
}

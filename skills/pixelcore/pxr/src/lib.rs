//! pxr — hand-pixeled 16-bit scenes with computed light. See README.md for the rules a scene follows.
pub mod body;
pub mod color;
pub mod frame;
pub mod setup;

pub use body::{Build, Facing, Head, Joints, Outfit, Pose};
pub use color::{hex, mix, oklch, ramp, Rgb};
pub use frame::{Form, Frame, Light, Look, Obj, Px, FRONT, LEFT, RIGHT, TOP, UNDER};
pub use setup::{Emit, MatId, MatOpts, Setup};

use rayon::prelude::*;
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

fn rgb_of(setup: &Setup, idx: &[u8], scale: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * scale * scale * 3];
    for y in 0..h * scale { for x in 0..w * scale { let c = setup.pal[idx[(y / scale) * w + x / scale] as usize]; let o = (y * w * scale + x) * 3; out[o..o + 3].copy_from_slice(&c); } }
    out
}

/// render a scene: checks, then frame 0 as PNG, and unless --still, the loop as GIF (exact palette) and MP4 (ffmpeg)
///   cargo run --release --example <scene> -- [--out base] [--still] [--scale 3]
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
    // checks on frame 0's objects
    let f0 = build(0);
    for name in f0.unjointed_people() { fails.push(format!("people: \"{name}\" is a person drawn without pxr::body: draw it with Frame::body, or mark it .stylised(\"why\") if the brief wants another kind of figure")); }
    for name in f0.unsupported() { fails.push(format!("support: \"{name}\" touches nothing: connect it, or mark it .floats(\"why\")")); }
    let t0 = Instant::now();
    let rendered: Vec<(Vec<u8>, f32)> = if still { vec![f0.render_stats()] } else { (0..nf).into_par_iter().map(|f| build(f).render_stats()).collect() };
    let orph = rendered[0].1;
    let frames: Vec<Vec<u8>> = rendered.into_iter().map(|r| r.0).collect();
    let ms = t0.elapsed().as_secs_f32() * 1000.0;
    println!("{} frame(s) {}×{} in {:.0} ms ({:.1} ms/frame on {} threads); palette {} colours", frames.len(), cfg.w, cfg.h, ms, ms / frames.len() as f32, rayon::current_num_threads(), setup.pal.len());
    println!("lone px {:.2} % (≤ 1 %; particles not counted)", orph * 100.0);
    if orph > 0.01 { fails.push(format!("pixels: {:.2} % lone px: marks are clusters of 2 px or more", orph * 100.0)); }
    if !still {
        // the loop closes: frame nf (t = one full loop) is frame 0 again
        let wrap = build(nf).render();
        let diff = wrap.iter().zip(&frames[0]).filter(|(a, b)| a != b).count();
        let steps: Vec<usize> = (0..nf).map(|k| frames[k].iter().zip(&frames[(k + 1) % nf]).filter(|(a, b)| a != b).count()).collect();
        let worst = *steps.iter().max().unwrap();
        println!("loop: seam {} px against the largest step {} px; t = loop gives {} px different from frame 0", steps[nf - 1], worst, diff);
        if diff > 0 { fails.push(format!("loop: the frame one loop later differs from frame 0 by {diff} px: drive motion with pxr::phase(t, seconds, cycles)")); }
        if worst == 0 { fails.push("motion: every frame is the same".into()); }
    }
    // files
    let save_png = |path: &str, idx: &[u8]| {
        let file = std::fs::File::create(path).expect("png");
        let mut e = png::Encoder::new(std::io::BufWriter::new(file), (cfg.w * scale) as u32, (cfg.h * scale) as u32);
        e.set_color(png::ColorType::Rgb); e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&rgb_of(setup, idx, scale, cfg.w, cfg.h)).unwrap();
    };
    save_png(&format!("{out}.png"), &frames[0]);
    if !still {
        let gs = scale;
        let file = std::fs::File::create(format!("{out}.gif")).expect("gif");
        let pal: Vec<u8> = setup.pal.iter().flatten().copied().collect();
        let mut enc = gif::Encoder::new(std::io::BufWriter::new(file), (cfg.w * gs) as u16, (cfg.h * gs) as u16, &pal).unwrap();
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
            { let s = p.stdin.as_mut().unwrap(); for fr in &frames { s.write_all(&rgb_of(setup, fr, scale, cfg.w, cfg.h)).unwrap(); } }
            p.wait().ok();
        }
        println!("wrote {out}.png, {out}.gif, {out}.mp4");
    } else { println!("wrote {out}.png"); }
    for f in &fails { println!("FAIL  {f}"); }
    if !fails.is_empty() { std::process::exit(1); }
}

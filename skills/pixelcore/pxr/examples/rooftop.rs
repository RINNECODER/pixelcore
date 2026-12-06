//! Megacity rooftop, night, rain. A hand-pixeled 16-bit frame lit by its own signs.
//!
//! COLOUR DECISIONS (references/color.md)
//! - value: the focal pair is the figure's dark silhouette against the sign's pink pool; the darkest darks sit in the
//!   foreground clutter, the lightest lights are the tube cores beside the figure.
//! - lights: the pink sign is the key (right, near); the cyan hologram is the second light (left, far); one small
//!   amber door lamp is the warm accent. Fill is the night sky, blue-violet, so shade leans blue-violet.
//! - harmony: pink vs cyan (near-complements) carry the frame; amber stays under ~2 % of it.
//! - air: violet haze that the city lights from below; far planes give in to it (lighter, greyer, less chroma).
//! - ramps: hue drifts toward the light as it brightens and toward the sky as it darkens; chroma peaks mid-ramp.
use pxr::*;

const W: usize = 384;
const H: usize = 216;
const FPS: usize = 24;
const SEC: usize = 6;
const FLOOR: i32 = 158;

struct M { sky: MatId, cloud: MatId, far: MatId, mid: MatId, near: MatId, win_warm: MatId, win_cool: MatId, beacon: MatId,
    screen: MatId, holo: MatId, holo_dim: MatId, car: MatId, tail: MatId, head: MatId, concrete: MatId, floor: MatId, steel: MatId,
    rust: MatId, brick: MatId, wood: MatId, coat: MatId, trousers: MatId, skin: MatId, canopy: MatId, pink: MatId, cyan: MatId, amber: MatId,
    vend: MatId, rain: MatId, crate_: MatId, cable: MatId, moon: MatId, sign_back: MatId, yellow: MatId, green: MatId, fur: MatId }

fn setup() -> (Setup, M, Look) {
    let mut s = Setup::new();
    // the lights, by colour (each one a source in the scene)
    let f_sky = s.light(oklch(0.42, 0.08, 268.0));     // the night sky's fill
    let f_pink = s.light(oklch(0.72, 0.2, 350.0));     // the sign
    let f_cyan = s.light(oklch(0.82, 0.13, 200.0));    // the hologram, the vending glow
    let f_amber = s.light(oklch(0.82, 0.14, 70.0));    // the door lamp, warm windows
    let f_red = s.light(oklch(0.6, 0.2, 25.0));        // beacons, tail lights
    let f_yellow = s.light(oklch(0.88, 0.16, 95.0));  // small shop signs: a third accent, rare
    let f_green = s.light(oklch(0.84, 0.17, 150.0));  // one pharmacy-style cross: rarer still
    let o = MatOpts::default();
    let emit = |family, power, reach, glow, spacing| MatOpts { emit: Some(Emit { family, power, reach, glow, spacing }), ..Default::default() };
    let m = M {
        // the sky: dark violet at the top to a hazy magenta-violet at the horizon (lit from below by the city)
        sky: s.material("night-sky", &ramp([0.14, 0.04, 280.0], [0.42, 0.08, 320.0], 7, Some(0.08)), MatOpts { unlit: true, ..o }),
        cloud: s.material("smog", &ramp([0.2, 0.05, 290.0], [0.5, 0.1, 340.0], 4, None), MatOpts { unlit: true, ..o }),
        moon: s.material("moon", &ramp([0.7, 0.03, 290.0], [0.95, 0.02, 80.0], 3, None), emit(f_sky, 0.4, 60.0, 2, 30)),
        // planes behind the play plane: same buildings, less value range and chroma as the air takes them
        far: s.material("far-towers", &ramp([0.24, 0.05, 290.0], [0.36, 0.06, 310.0], 3, None), o),
        mid: s.material("mid-towers", &ramp([0.16, 0.05, 275.0], [0.38, 0.06, 300.0], 4, None), MatOpts { outline: true, texture: &[Texture::Streaks { len: 9, amount: 0.25 }], ..o }),
        near: s.material("near-towers", &ramp([0.13, 0.04, 270.0], [0.42, 0.06, 320.0], 5, Some(0.07)), MatOpts { outline: true, texture: &[Texture::Streaks { len: 12, amount: 0.3 }, Texture::Grain { size: 2, amount: 0.06 }], ..o }),
        win_warm: s.material("warm-windows", &ramp([0.55, 0.12, 50.0], [0.9, 0.12, 85.0], 3, None), emit(f_amber, 0.05, 20.0, 0, 64)),
        win_cool: s.material("cool-windows", &ramp([0.55, 0.09, 220.0], [0.9, 0.08, 195.0], 3, None), emit(f_cyan, 0.05, 20.0, 0, 64)),
        beacon: s.material("red-beacon", &ramp([0.5, 0.18, 25.0], [0.85, 0.1, 40.0], 3, None), emit(f_red, 0.6, 30.0, 2, 8)),
        screen: s.material("ad-screen", &ramp([0.45, 0.16, 330.0], [0.9, 0.08, 350.0], 4, None), emit(f_pink, 0.8, 70.0, 2, 12)),
        holo: s.material("hologram", &ramp([0.6, 0.11, 215.0], [0.97, 0.05, 190.0], 4, None), emit(f_cyan, 2.0, 170.0, 2, 10)),
        holo_dim: s.material("hologram-scanline", &ramp([0.4, 0.09, 225.0], [0.6, 0.1, 210.0], 2, None), MatOpts { unlit: true, ..o }),
        car: s.material("car-shell", &ramp([0.18, 0.03, 270.0], [0.55, 0.04, 250.0], 4, None), MatOpts { shine: 0.8, outline: true, ..o }),
        tail: s.material("tail-light", &ramp([0.45, 0.17, 25.0], [0.8, 0.12, 30.0], 3, None), emit(f_red, 0.3, 24.0, 1, 8)),
        head: s.material("head-light", &ramp([0.8, 0.04, 220.0], [0.98, 0.02, 100.0], 3, None), emit(f_cyan, 0.4, 40.0, 1, 8)),
        // the roof: local colours near neutral so the lights' colours read on them
        concrete: s.material("parapet-concrete", &ramp([0.2, 0.03, 285.0], [0.72, 0.03, 40.0], 6, Some(0.04)), MatOpts { outline: true, texture: &[Texture::Grain { size: 2, amount: 0.12 }, Texture::Streaks { len: 6, amount: 0.3 }], ..o }),
        floor: s.material("wet-roof", &ramp([0.16, 0.03, 280.0], [0.6, 0.03, 330.0], 6, Some(0.04)), MatOpts { shine: 0.9, reflect: 0.3, texture: &[Texture::Patches { size: 10, amount: 0.35 }], ..o }),
        steel: s.material("painted-steel", &ramp([0.2, 0.04, 260.0], [0.78, 0.04, 210.0], 5, Some(0.06)), MatOpts { shine: 0.5, outline: true, ..o }),
        rust: s.material("rusted-steel", &ramp([0.2, 0.05, 330.0], [0.68, 0.1, 50.0], 5, Some(0.11)), MatOpts { outline: true, ..o }),
        brick: s.material("hut-brick", &ramp([0.2, 0.05, 320.0], [0.66, 0.09, 35.0], 5, Some(0.1)), MatOpts { outline: true, texture: &[Texture::Grain { size: 2, amount: 0.1 }], ..o }),
        wood: s.material("tank-staves", &ramp([0.2, 0.04, 330.0], [0.66, 0.08, 60.0], 5, Some(0.09)), MatOpts { outline: true, ..o }),
        crate_: s.material("crate-ply", &ramp([0.24, 0.04, 320.0], [0.75, 0.07, 70.0], 5, Some(0.08)), MatOpts { outline: true, ..o }),
        coat: s.material("wax-coat", &ramp([0.14, 0.03, 260.0], [0.52, 0.05, 220.0], 5, Some(0.05)), MatOpts { shine: 0.7, outline: true, ..o }),
        trousers: s.material("wool-trousers", &ramp([0.15, 0.03, 290.0], [0.46, 0.04, 260.0], 4, None), MatOpts { outline: true, ..o }),
        skin: s.material("skin", &ramp([0.36, 0.06, 20.0], [0.76, 0.07, 55.0], 3, None), MatOpts { outline: true, ..o }),
        canopy: s.material("umbrella", &ramp([0.18, 0.03, 250.0], [0.55, 0.05, 210.0], 4, None), MatOpts { shine: 0.9, outline: true, ..o }),
        cable: s.material("rubber-cable", &ramp([0.12, 0.02, 280.0], [0.34, 0.03, 280.0], 3, None), o),
        sign_back: s.material("sign-backing", &ramp([0.12, 0.03, 300.0], [0.3, 0.04, 320.0], 3, None), MatOpts { outline: true, ..o }),
        pink: s.material("pink-neon", &ramp([0.5, 0.2, 345.0], [0.96, 0.05, 355.0], 4, None), emit(f_pink, 2.2, 190.0, 3, 6)),
        cyan: s.material("cyan-neon", &ramp([0.55, 0.12, 215.0], [0.97, 0.04, 195.0], 4, None), emit(f_cyan, 2.0, 120.0, 2, 8)),
        amber: s.material("amber-lamp", &ramp([0.6, 0.14, 55.0], [0.97, 0.06, 90.0], 3, None), emit(f_amber, 2.4, 90.0, 2, 6)),
        vend: s.material("vending-glow", &ramp([0.6, 0.08, 215.0], [0.96, 0.03, 180.0], 3, None), emit(f_cyan, 1.8, 80.0, 2, 6)),
        yellow: s.material("yellow-neon", &ramp([0.62, 0.14, 85.0], [0.98, 0.07, 100.0], 3, None), emit(f_yellow, 0.7, 40.0, 1, 4)),
        green: s.material("green-neon", &ramp([0.6, 0.15, 150.0], [0.97, 0.07, 140.0], 3, None), emit(f_green, 0.6, 36.0, 1, 4)),
        fur: s.material("cat-fur", &ramp([0.22, 0.03, 300.0], [0.62, 0.05, 40.0], 4, Some(0.06)), MatOpts { outline: true, ..o }),
        rain: s.material("rain", &ramp([0.4, 0.04, 260.0], [0.85, 0.03, 220.0], 3, None), MatOpts { shine: 1.0, ..o }),
    };
    s.finish(0.55);
    let look = Look {
        ambient: 0.42, ambient_family: Some(f_sky), plane_depth: 22.0, soft: 0.5, max_lights: 256, mix_steps: 2, rim: 1.0,
        vanish: Some((W as f32 * 0.47, 112.0)),   // eye level of someone standing on the roof, looking out a little left of centre
        focal: Some(110.0), contact: 0.75, contact_reach: 7.0,
        // the moon is up and to the right, behind the city: sky light falls from above and behind, shadows come toward us
        sky_dir: [0.35, 1.0, -0.35], sky_reach: 40.0,
        // the roof recedes from the parapet (plane 4) to the frame's bottom (plane 8): what stands on it takes that depth
        floor: Some([(FLOOR - 2) as f32, 88.0, H as f32, 176.0]),
        // DEPTH: the city's violet air swallows the far towers (lighter, greyer, cooler); the near clutter goes darker
        haze: Some(Haze { colour: oklch(0.36, 0.07, 305.0), from: 80.0, to: 15.0, max: 0.6, levels: 3 }),
        near: Some((165.0, 180.0, 0.3)),
        ripple: 1.0, ripple_phase: 0.0, camera: (0.0, 0.0),
    };
    (s, m, look)
}

/// an unlit vertical gradient across `n` steps, each band edge dithered
fn band(y: i32, y0: f32, y1: f32, n: i32, x: i32) -> Px {
    let s = ((y as f32 - y0) / (y1 - y0)).clamp(0.0, 0.999) * (n - 1) as f32;
    let (k, fr) = (s.floor(), s.fract());
    let up = ((fr - 0.7) / 0.3).clamp(0.0, 1.0);
    Px::Step((k as i32 + (frame::bayer(x as usize, y as usize) < up) as i32) as i8)
}

fn scene(f: &mut Frame, m: &M, look: &Look) {
    f.look = Look { ..*look };
    let t = f.t;
    let ph = move |c| phase(t, SEC, c);
    f.look.ripple_phase = ph(3);
    // LAYERS: the roof is the main layer, locked to the frame; the viewer sways a little, so the city behind drifts,
    // the sky most and the mid towers least (a parallax read of depth)
    f.layers[0].parallax = 0.0;
    let (l_sky, l_far, l_mid) = (f.layer("sky", -1.0), f.layer("far-city", -0.6), f.layer("mid-city", -0.3));
    f.look.camera = ((ph(1) * std::f32::consts::TAU).sin() * 2.0, 0.0);
    // ---------------- sky, moon, smog
    let sky = f.obj(Obj::new("sky", m.sky, 0).no_cast().layer(l_sky));
    f.rect(sky, -4, 0, W as i32 + 8, H as i32, FRONT);
    f.pattern(sky, |x, y, _, _| band(y, 6.0, 150.0, 7, x));
    let moon = f.obj(Obj::new("moon", m.moon, 0).floats("the moon").no_cast().layer(l_sky));
    f.ellipse(moon, 300.0, 34.0, 11.0, 11.0, FRONT);
    let mut r = Rng::new(3);
    for k in 0..9 {
        let (cx, cy, wdt) = (r.range(-20.0, 400.0), r.range(18.0, 90.0), r.range(40.0, 110.0));
        let c = f.obj(Obj::new("smog", m.cloud, 0).floats("a cloud").no_cast().layer(l_sky));
        let drift = ph(1) * 0.0 + k as f32 * 0.0;
        for b in 0..5 { f.ellipse(c, cx + drift + (b as f32 - 2.0) * wdt * 0.2, cy + ((b * 7) % 5) as f32 - 2.0, wdt * 0.22, 4.0 + (b % 3) as f32, FRONT); }
        f.pattern(c, move |x, y, _, _| band(y, cy - 6.0, cy + 6.0, 4, x));   // lit from below by the city
    }
    // ---------------- far city (plane 1)
    let mut r = Rng::new(11);
    let mut x = -6.0;
    while x < W as f32 {
        let (w, top) = (r.range(8.0, 22.0), r.range(64.0, 120.0));
        let b = f.obj(Obj::new("far-tower", m.far, 1).no_cast().layer(l_far));
        f.block(b, x as i32, top as i32, w as i32, H as i32 - top as i32, 2);
        if r.next() < 0.3 { f.rect(b, x as i32 + w as i32 / 2, top as i32 - 6, 1, 6, FRONT); }
        let seed = (x * 13.0) as i32;
        let (ww, wc) = (m.win_warm, m.win_cool);
        f.pattern(b, move |px, py, u, v| {
            if (u % 4 == 1 || u % 4 == 2) && v % 4 == 2 && v > 2 { let _ = (px, py); let h = (((u / 4) * 7349 + v * 1931 + seed) as u32).wrapping_mul(2654435761) >> 24; if h < 30 { return Px::Mat(if h < 18 { ww } else { wc }, 0); } }
            Px::Keep
        });
        x += w + r.range(0.0, 3.0);
    }
    // ---------------- mid city (plane 2): setbacks, crowns, window bays, one ad screen
    let mut r = Rng::new(29);
    let mut x = -10.0;
    let mut screen_done = false;
    while x < W as f32 + 10.0 {
        let (w, top) = (r.range(22.0, 44.0), r.range(52.0, 104.0));
        let (xi, ti, wi) = (x as i32, top as i32, w as i32);
        let b = f.obj(Obj::new("mid-tower", m.mid, 2).layer(l_mid));
        f.block(b, xi, ti, wi, H as i32 - ti, 4);
        if r.next() < 0.6 { let (sw, sh) = ((w * 0.6) as i32, r.range(6.0, 14.0) as i32); f.block(b, xi + (wi - sw) / 2, ti - sh, sw, sh, 3); }
        let crown = r.next();
        if crown < 0.4 {
            f.rect(b, xi + wi / 2, ti - 30, 1, 30, FRONT);
            if (f.f + (x as usize)) % 48 < 8 { let bc = f.obj(Obj::new("beacon", m.beacon, 2).layer(l_mid)); f.rect(bc, xi + wi / 2 - 1, ti - 32, 3, 2, FRONT); }
        }
        let seed = (x * 31.0) as i32;
        let (ww, wc) = (m.win_warm, m.win_cool);
        let lit = r.range(0.15, 0.4);
        f.pattern(b, move |px, py, u, v| {
            if v > 3 && v % 6 == 5 { return Px::Step(-1); }                         // floor ledges
            if v > 3 && u % 4 != 0 && u < wi - 1 && v % 6 < 4 && v % 6 > 0 {
                let cell = ((u / 4) * 97 + (v / 6) * 131 + seed) as u32;
                let h = (cell.wrapping_mul(2654435761) >> 22) as f32 / 1024.0;
                if h < lit { return Px::Mat(if h < lit * 0.65 { ww } else { wc }, if (px + py) % 7 == 0 { 2 } else { 1 }); }
                return Px::Step(-1);
            }
            Px::Keep
        });
        if !screen_done && x > 100.0 && w > 30.0 && top < 75.0 {
            screen_done = true;
            let s = f.obj(Obj::new("ad-screen", m.screen, 2).layer(l_mid));
            f.rect(s, xi + 4, ti + 10, wi - 8, 16, FRONT);
            let off = (ph(3) * 16.0) as i32;
            let sm = m.sign_back;
            f.pattern(s, move |_, _, u, v| if (u + v + off) % 16 < 5 { Px::Mat(sm, 2) } else { Px::Keep });
        }
        x += w + r.range(4.0, 12.0);
    }
    // ---------------- hover cars (between planes 2 and 3)
    for (lane, (y, n, cyc, dir)) in [(92, 3, 1u32, 1.0f32), (122, 2, 2, -1.0)].iter().enumerate() {
        for i in 0..*n {
            let u = (ph(*cyc) + i as f32 / *n as f32).fract();
            let x = if *dir > 0.0 { -30.0 + u * 444.0 } else { 414.0 - u * 444.0 };
            let (xi, yi) = (x as i32, *y + ((i * 5) % 7) as i32);
            let c = f.obj(Obj::new("hover-car", m.car, 3).floats("a hover car"));
            f.poly(c, &[(xi as f32, yi as f32 + 4.0), (xi as f32 + 2.0, yi as f32 + 1.0), (xi as f32 + 7.0, yi as f32), (xi as f32 + 12.0, yi as f32 + 1.0), (xi as f32 + 15.0, yi as f32 + 4.0)], TOP);
            f.rect(c, xi, yi + 4, 16, 2, FRONT);
            let (front, back) = if *dir > 0.0 { (xi + 15, xi) } else { (xi, xi + 15) };
            let hl = f.obj(Obj::new("headlight", m.head, 3).floats("a hover car"));
            f.rect(hl, front, yi + 4, 1, 1, FRONT);
            let tl = f.obj(Obj::new("tail-light", m.tail, 3).floats("a hover car"));
            f.rect(tl, back, yi + 4, 1, 1, FRONT);
            let _ = lane;
        }
    }
    // ---------------- near towers at the frame's edges (plane 3), the projector, the koi
    for (x, w, top) in [(-8, 54, 38), (338, 60, 30)] {
        let b = f.obj(Obj::new("near-tower", m.near, 3));
        f.block(b, x, top, w, H as i32 - top, 10);
        let (ww, wc, seed) = (m.win_warm, m.win_cool, x);
        f.pattern(b, move |_, _, u, v| {
            if v % 9 == 8 { return Px::Step(-1); }
            if u % 6 > 0 && u % 6 < 4 && v % 9 > 1 && v % 9 < 7 && u < w - 1 {
                let h = (((u / 6) * 53 + (v / 9) * 89 + seed) as u32).wrapping_mul(2654435761) >> 24;
                if h < 70 { return Px::Mat(if h < 40 { ww } else { wc }, if v % 9 == 2 { 2 } else { 1 }); }
                return Px::Step(-1);
            }
            Px::Keep
        });
    }
    // small signs on the near towers: a dark backing bolted to the face, letters in neon (yellow and green are the
    // rare third and fourth accents: a few dozen px each)
    let flick = (f.f / 6) % 9 == 4;
    for (x, y, text, mat, vertical) in [(8, 88, "BAR", m.yellow, true), (366, 58, "24H", m.yellow, true), (365, 100, "+", m.green, false)] {
        let n = text.chars().count() as i32;
        let sc = if text == "+" { 2 } else { 1 };
        let (bw, bh) = if vertical { (3 * sc + 4, n * 6 * sc + 3) } else { (n * 4 * sc + 3, 5 * sc + 4) };
        let back = f.obj(Obj::new("sign-backing", m.sign_back, 3));
        f.block(back, x, y, bw, bh, 2);
        let lit = if flick && text == "BAR" { m.sign_back } else { mat };
        let glyphs = f.obj(Obj::new("sign-letters", lit, 3));
        f.text(glyphs, x + 2, y + 2, text, sc, vertical, FRONT);
    }
    let proj = f.obj(Obj::new("projector-tower", m.near, 3));
    f.block(proj, 40, 112, 46, 60, 5);
    let pj = f.obj(Obj::new("projector", m.steel, 3));
    f.block(pj, 58, 106, 10, 6, 3);
    // the koi: a body of discs along a swaying spine, a forked tail, fins; cyan with scanlines
    let (kx, ky) = (70.0f32, 64.0f32 + (ph(1) * std::f32::consts::TAU).sin() * 2.0);
    let swim = ph(2) * std::f32::consts::TAU;
    let koi = f.obj(Obj::new("hologram-koi", m.holo, 3).floats("a hologram").no_cast());
    let spine = |s: f32| (kx - 34.0 + s * 68.0, ky + (0.5 + 5.0 * s * s) * (std::f32::consts::PI * 1.6 * s - swim).sin());
    let rad = |s: f32| if s < 0.2 { 4.0 + 6.0 * (s / 0.2).sqrt() } else { 10.0 * (1.0 - (s - 0.2) / 0.8).max(0.0).powf(1.2) + 1.0 };
    for k in 0..=40 { let s = k as f32 / 40.0; let (x, y) = spine(s); f.ellipse(koi, x, y, rad(s) * 0.7, rad(s), FRONT); }
    let (tx, ty) = spine(1.0);
    let tw = (std::f32::consts::PI * 1.6 - swim).sin() * 4.0;
    f.poly(koi, &[(tx - 2.0, ty), (tx + 12.0, ty - 10.0 + tw), (tx + 7.0, ty + tw * 0.5), (tx + 12.0, ty + 10.0 + tw)], FRONT);
    let (fx, fy) = spine(0.3);
    let flap = (swim * 2.0).sin() * 2.0;
    f.poly(koi, &[(fx - 2.0, fy + 6.0), (fx + 8.0, fy + 14.0 + flap), (fx + 4.0, fy + 7.0)], FRONT);
    f.poly(koi, &[(fx + 4.0, fy - 8.0), (fx + 16.0, fy - 15.0), (fx + 18.0, fy - 6.0)], FRONT);
    let hd = m.holo_dim;
    let scan = (ph(12) * 3.0) as i32;
    f.pattern(koi, move |_, y, _, _| if (y + scan) % 3 == 0 { Px::Mat(hd, 1) } else { Px::Keep });
    let eye = f.obj(Obj::new("koi-eye", m.holo_dim, 3).floats("a hologram").no_cast());
    let (ex, ey) = spine(0.05);
    f.rect(eye, ex as i32 - 1, ey as i32 - 2, 2, 1, FRONT);
    // ---------------- the parapet, its rail, the floor (plane 4)
    let par = f.obj(Obj::new("parapet", m.concrete, 4));
    f.block(par, -4, 146, W as i32 + 8, 10, 8);
    f.pattern(par, |x, _, _, v| if v >= 4 && v <= 5 && (x / 6) % 2 == 0 { Px::Step(1) } else if x % 24 == 0 { Px::Step(-1) } else { Px::Keep });
    let rail = f.obj(Obj::new("railing", m.steel, 4));
    f.rect(rail, 0, 132, W as i32, 1, TOP);
    f.rect(rail, 0, 139, W as i32, 1, FRONT);
    for x in (6..W as i32).step_by(18) { f.rect(rail, x, 132, 1, 14, RIGHT); }
    let floor = f.obj(Obj::new("roof-floor", m.floor, 4).floor());
    f.rect(floor, 0, FLOOR - 2, W as i32, H as i32 - FLOOR + 2, TOP);
    f.pattern(floor, |x, y, _, v| {
        let row = [3, 9, 18, 31, 48];
        if row.contains(&v) { return Px::Step(-1); }
        let k = |x: i32| (((x - 179) * 18) as f32 / (y - FLOOR + 18) as f32 / 26.0).floor();
        if k(x) != k(x + 1) { return Px::Step(-1); }   // seams toward a vanishing point: where the slab index changes
        // puddles: where the roof sags, flattened by perspective (nearer rows are taller)
        let squash = 1.0 + 3.0 * (1.0 - (y - FLOOR) as f32 / (H as i32 - FLOOR) as f32);
        if noise(x as f32, y as f32 * squash, 11.0, 4) > 0.72 { return Px::Gloss(90); }
        Px::Keep
    });
    // ---------------- props (plane 5)
    // the water tank on stilts
    let tank = f.obj(Obj::new("water-tank", m.wood, 5).ground(FLOOR + 8));
    f.rect(tank, 104, 90, 34, 34, Form::CylV(121.0, 17.0));
    f.ellipse(tank, 121.0, 90.0, 18.0, 4.0, TOP);
    f.pattern(tank, |_, _, u, v| if v > 4 && (v == 12 || v == 24 || v == 33) { Px::Step(-2) } else if u % 5 == 0 && v > 4 { Px::Step(-1) } else { Px::Keep });
    let legs = f.obj(Obj::new("tank-legs", m.rust, 5).ground(FLOOR + 8));
    for lx in [107, 120, 134] { f.rect(legs, lx, 124, 2, FLOOR + 8 - 124, Form::CylV(lx as f32 + 1.0, 1.0)); }
    f.line(legs, 107, 128, 134, 150, 1, FRONT); f.line(legs, 134, 128, 107, 150, 1, FRONT);
    // AC units with turning fans
    for (x, y, w, h, spin) in [(16, 140, 40, 22, 6u32), (22, 120, 30, 20, 8)] {
        let ac = f.obj(Obj::new("ac-unit", m.steel, 5).ground(FLOOR + 6));
        f.block(ac, x, y, w, h, 12);
        let (fx, fy, fr) = (x as f32 + h as f32 * 0.5 + 1.0, y as f32 + h as f32 * 0.5, h as f32 * 0.36);
        let a0 = ph(spin) * std::f32::consts::TAU / 3.0;
        let fan = f.obj(Obj::new("fan-blades", m.cable, 5));
        f.ellipse(fan, fx, fy, fr, fr, FRONT);
        let blade = f.obj(Obj::new("fan-blade", m.steel, 5));
        for b in 0..3 { let a = a0 + b as f32 * std::f32::consts::TAU / 3.0; f.line(blade, fx as i32, fy as i32, (fx + a.cos() * (fr - 1.0)) as i32, (fy + a.sin() * (fr - 1.0)) as i32, 1, FRONT); }
        f.pattern(ac, move |_, _, u, v| if u > h + 2 && v > 3 && v < h - 3 && v % 3 == 0 { Px::Step(-1) } else { Px::Keep });
    }
    // the cat on the top unit, its tail on a 1 s swing
    // a sprite: values per cell (material, step, depth), lit like everything else; three tail frames
    let k = Cell::of(m.fur);
    let legend = [('k', k), ('d', k.step(-1)), ('n', k.depth(2.0)), ('e', Cell::of(m.green))];
    let cat = Sprite::ascii(&[
        &[".k.k.......", ".kkk.......", ".nek.......", "..kkk......", "..kkkk.....", "..kkkkk..k.", "..kdkkkkkk.", "..k.k.kk..."],
        &[".k.k.......", ".kkk.......", ".nek.......", "..kkk......", "..kkkk.....", "..kkkkk....", "..kdkkkkkkk", "..k.k.kk..."],
        &[".k.k.......", ".kkk.......", ".nek.......", "..kkk......", "..kkkk...k.", "..kkkkk..k.", "..kdkkkkk..", "..k.k.kk..."],
    ], &legend, Relief::Round { depth: 3.0 });
    let tail = [0usize, 1, 0, 2][(ph(3) * 4.0) as usize % 4];
    f.sprite(Obj::new("cat", m.fur, 5), &cat, tail, 27, 111, false);
    // the door hut, its lamp, the vending machine
    let hut = f.obj(Obj::new("door-hut", m.brick, 5).ground(FLOOR + 10));
    f.block(hut, 214, 112, 52, 56, 14);
    f.pattern(hut, |_, _, u, v| if v % 4 == 3 || (u + (v / 4) % 2 * 4) % 8 == 0 { Px::Step(-1) } else { Px::Keep });
    let roofslab = f.obj(Obj::new("hut-roof", m.concrete, 5));
    f.block(roofslab, 210, 107, 60, 5, 16);   // a concrete slab that covers the hut's top
    let door = f.obj(Obj::new("hut-door", m.steel, 5));
    f.rect(door, 230, 132, 18, 36, FRONT);
    f.pattern(door, |_, _, u, v| if u == 0 || v == 0 || v == 17 { Px::Step(-1) } else if u == 14 && v == 18 { Px::Step(2) } else { Px::Keep });
    let lamp = f.obj(Obj::new("door-lamp", m.amber, 6));   // it hangs out from the wall, in front of it
    f.rect(lamp, 235, 125, 8, 2, FRONT);
    let lamp_hood = f.obj(Obj::new("lamp-hood", m.steel, 6));
    f.rect(lamp_hood, 233, 123, 12, 2, TOP);
    let vend = f.obj(Obj::new("vending-machine", m.steel, 5).ground(FLOOR + 10));
    f.block(vend, 270, 130, 20, 38, 10);
    let glow = f.obj(Obj::new("vending-front", m.vend, 5));
    f.rect(glow, 273, 134, 12, 18, FRONT);
    let (cy_, am, pk) = (m.cyan, m.amber, m.pink);
    f.pattern(glow, move |_, _, u, v| if u % 3 != 0 && v % 4 == 2 { Px::Mat([pk, am, cy_][((u / 3 + v / 4) % 3) as usize], 2) } else { Px::Keep });
    // the neon sign on its legs, the cable down to the parapet
    let legs2 = f.obj(Obj::new("sign-legs", m.rust, 5).ground(FLOOR + 6));
    for lx in [306, 330] { f.rect(legs2, lx, 104, 3, FLOOR + 6 - 104, Form::CylV(lx as f32 + 1.5, 1.5)); }
    f.line(legs2, 307, 120, 331, 150, 1, FRONT); f.line(legs2, 331, 120, 307, 150, 1, FRONT);
    let back = f.obj(Obj::new("sign-backing", m.sign_back, 5));
    f.block(back, 292, 46, 52, 60, 6);
    let border = f.obj(Obj::new("sign-border", m.cyan, 5));
    for (a, b, c, d) in [(296, 50, 339, 50), (339, 50, 339, 101), (339, 101, 296, 101), (296, 101, 296, 50)] { f.line(border, a, b, c, d, 1, FRONT); }
    let flick = { let k = f.f % 48; (14..16).contains(&k) || k == 19 || (96..99).contains(&f.f) };
    let glyphs: [&[(i32, i32, i32, i32)]; 3] = [
        &[(2, 0, 2, 1), (0, 1, 4, 1), (2, 1, 2, 4), (2, 2, 0, 4), (2, 2, 4, 4)],
        &[(0, 0, 4, 0), (4, 0, 4, 4), (4, 4, 0, 4), (0, 4, 0, 0), (0, 2, 4, 2)],
        &[(0, 1, 4, 1), (3, 0, 3, 4), (3, 1, 0, 4)],
    ];
    for (g, strokes) in glyphs.iter().enumerate() {
        let mat = if g == 1 && flick { m.sign_back } else { m.pink };
        let o = f.obj(Obj::new("neon-glyph", mat, 5));
        let (gx, gy) = (305, 55 + g as i32 * 15);
        for (a, b, c, d) in strokes.iter() { f.line(o, gx + a * 6, gy + b * 3, gx + c * 6, gy + d * 3, 2, FRONT); }
    }
    let cab = f.obj(Obj::new("sign-cable", m.cable, 5));
    let mut prev = (294, 92);
    for k in 1..=8 { let u = k as f32 / 8.0; let p = ((294.0 - u * 26.0) as i32, (92.0 + u * 40.0 + (u * std::f32::consts::PI).sin() * 6.0) as i32); f.line(cab, prev.0, prev.1, p.0, p.1, 1, FRONT); prev = p; }
    // ---------------- the figure under a clear umbrella (plane 6), seen from behind, facing the city: the focal point
    let (px, gy) = (172.0f32, (FLOOR + 40) as f32);
    let wind = (ph(2) * std::f32::consts::TAU).sin();
    let tilt = (ph(1) * std::f32::consts::TAU).sin() * 1.2;
    let mut pose = Pose::stand();
    pose.upper[1] = 140.0;          // the right arm up, holding the umbrella's shaft
    pose.elbow[1] = -40.0;         // forearm straight up from the elbow
    pose.upper[0] = -6.0;
    pose.sway = -1.5 * wind;        // the coat's hem in the wind
    let build = Build { height: 66.0, heads: 7.0, shoulders: 0.12, hips: 0.1, girth: 1.0 };
    let outfit = Outfit { skin: m.skin, hair: m.coat, top: m.coat, bottom: m.trousers, shoes: m.cable, skirt: 0.62, head: Head::Hood };
    let j = f.body(Obj::new("figure", m.coat, 6).ground(gy as i32), px, gy, &build, &outfit, Facing::Back, &pose);
    // the umbrella: shaft from the hand, a dome lit as a ball, ribs, an LED rim
    let um = f.obj(Obj::new("umbrella", m.canopy, 6));
    let hand = j.hand[1];
    let (ux, uy) = (hand.0 + tilt, j.crown - 12.0);
    let r = 30.0;
    f.line(um, hand.0 as i32, hand.1 as i32, ux as i32, uy as i32, 1, FRONT);
    let dome: Vec<(f32, f32)> = (0..=16).map(|k| { let a = std::f32::consts::PI * k as f32 / 16.0; (ux - r * a.cos(), uy + 5.0 - r * 0.55 * a.sin()) }).collect();
    f.poly(um, &dome, Form::Sphere(ux, uy + 5.0, r));
    let rib_y = uy + 5.0;
    f.pattern(um, move |x, y, _, _| { let dx = (x as f32 - ux) / r; if (y as f32) < rib_y - 1.0 && ((dx * 3.0).fract().abs() < 0.08) { Px::Step(-1) } else { Px::Keep } });
    let rim = f.obj(Obj::new("umbrella-led", m.cyan, 6));
    f.line(rim, (ux - r) as i32, rib_y as i32, (ux + r) as i32, rib_y as i32, 1, FRONT);
    // ---------------- foreground clutter (plane 7)
    let cr = f.obj(Obj::new("crates", m.crate_, 7).ground(H as i32 - 2));
    f.block(cr, 58, 186, 30, 28, 12);
    f.block(cr, 64, 168, 20, 18, 9);
    f.pattern(cr, |_, _, u, v| if u == 1 || v == 1 || (u - v).rem_euclid(14) == 0 { Px::Step(-1) } else { Px::Keep });
    let pipe = f.obj(Obj::new("floor-pipe", m.steel, 7));
    f.rect(pipe, 90, 202, 150, 5, Form::CylH(204.5, 2.5));
    for x in [100, 150, 200] { f.rect(pipe, x, 200, 3, 9, Form::CylV(x as f32 + 1.5, 1.5)); }
    // ---------------- rain: three speeds, each a whole number of falls per loop
    let mut r = Rng::new(77);
    for (n, len, cyc, plane) in [(70, 2, 5u32, 3u8), (50, 3, 7, 6), (18, 5, 9, 8)] {
        for _ in 0..n {
            let (x0, y0) = (r.range(0.0, W as f32), r.range(0.0, 1.0));
            let y = ((y0 + ph(cyc)).fract() * (H as f32 + 20.0)) as i32 - 10;
            let x = (x0 as i32 - y / 6).rem_euclid(W as i32);
            let d = f.obj(Obj::new("rain", m.rain, plane).floats("rain").no_cast());
            f.line(d, x, y, x + len / 3, y + len, 1, FRONT);
        }
    }
}

fn main() {
    let (s, m, look) = setup();
    run(Config { w: W, h: H, fps: FPS, seconds: SEC }, &s, |f| scene(f, &m, &look));
}

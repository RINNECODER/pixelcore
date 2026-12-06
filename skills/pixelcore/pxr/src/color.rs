//! Colour mechanism: OKLab/OKLCH conversion, mixing, ramps whose every input is an argument.
//! Nothing here chooses a colour; scenes do (references/color.md).

pub type Rgb = [u8; 3];
pub type Lab = [f32; 3];

#[inline]
pub fn to_lin(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
#[inline]
pub fn to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
    (s * 255.0).round() as u8
}
pub fn lin_to_lab(r: f32, g: f32, b: f32) -> Lab {
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}
pub fn lab_to_lin(c: Lab) -> [f32; 3] {
    let l = (c[0] + 0.396_337_78 * c[1] + 0.215_803_76 * c[2]).powi(3);
    let m = (c[0] - 0.105_561_35 * c[1] - 0.063_854_17 * c[2]).powi(3);
    let s = (c[0] - 0.089_484_18 * c[1] - 1.291_485_5 * c[2]).powi(3);
    [4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s, -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s, -0.004_196_086 * l - 0.703_418_6 * m + 1.707_614_7 * s]
}
pub fn lab(c: Rgb) -> Lab { lin_to_lab(to_lin(c[0]), to_lin(c[1]), to_lin(c[2])) }
pub fn rgb(c: Lab) -> Rgb { let l = lab_to_lin(c); [to_srgb(l[0]), to_srgb(l[1]), to_srgb(l[2])] }
pub fn oklch(l: f32, c: f32, h: f32) -> Rgb { let r = h.to_radians(); rgb([l, c * r.cos(), c * r.sin()]) }
pub fn lch(c: Rgb) -> [f32; 3] { let o = lab(c); [o[0], o[1].hypot(o[2]), (o[2].atan2(o[1]).to_degrees() + 360.0) % 360.0] }
pub fn dist(a: Lab, b: Lab) -> f32 { ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt() }
/// mix two colours in OKLab
pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb { let (x, y) = (lab(a), lab(b)); rgb([x[0] + (y[0] - x[0]) * t, x[1] + (y[1] - x[1]) * t, x[2] + (y[2] - x[2]) * t]) }
/// "#rrggbb" → Rgb
pub fn hex(s: &str) -> Rgb {
    let s = s.trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).expect("hex colour");
    [p(0), p(2), p(4)]
}
/// a ramp from one OKLCH colour to another, hue the short way round; chroma may bow toward `peak` mid-ramp
pub fn ramp(from: [f32; 3], to: [f32; 3], steps: usize, peak: Option<f32>) -> Vec<Rgb> {
    let dh = ((to[2] - from[2] + 540.0) % 360.0) - 180.0;
    (0..steps).map(|i| {
        let t = if steps == 1 { 0.0 } else { i as f32 / (steps - 1) as f32 };
        let lin = from[1] + (to[1] - from[1]) * t;
        let c = match peak { Some(p) => lin + (p - (from[1] + to[1]) / 2.0) * 4.0 * t * (1.0 - t), None => lin };
        oklch(from[0] + (to[0] - from[0]) * t, c.max(0.0), from[2] + dh * t)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip_in_gamut() {
        for c in [[0.6, 0.06, 200.0], [0.3, 0.08, 320.0], [0.85, 0.05, 70.0]] {
            let b = lch(oklch(c[0], c[1], c[2]));
            assert!((b[0] - c[0]).abs() < 0.01 && (b[1] - c[1]).abs() < 0.01 && (b[2] - c[2]).abs() < 2.0, "{c:?} -> {b:?}");
        }
    }
    #[test]
    fn ramp_takes_the_short_hue_path() {
        let r = ramp([0.4, 0.08, 350.0], [0.8, 0.08, 20.0], 3, None);
        let mid = lch(r[1])[2];
        assert!(mid > 355.0 || mid < 15.0, "mid hue {mid}");
    }
}

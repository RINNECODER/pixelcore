//! Detail mechanism: coherent noise, surface textures and a pixel font. Which texture, how much, and what text a sign
//! says are scene decisions (references/detail.md).
use crate::frame::{Form, Frame};

/// a surface texture, laid in the object's own u, v; every mark is a cluster of 2 px or more
#[derive(Clone, Copy, Debug)]
pub enum Texture {
    /// cells of `size` px (2+); a share `amount` of them a step darker, a smaller share a step lighter (grit, pitting)
    Grain { size: u8, amount: f32 },
    /// vertical runs about `len` px long, 1 px wide in 2 px columns, a step darker (grime under ledges, rain stains)
    Streaks { len: u8, amount: f32 },
    /// soft blotches about `size` px across, a step darker where the noise is low and lighter where high (wear, damp)
    Patches { size: u8, amount: f32 },
    /// courses `w` × `h` px with a joint a step darker, every other course offset by half (brick, tile, panels)
    Courses { w: u8, h: u8 },
}

#[inline]
pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13; h = h.wrapping_mul(0x5bd1_e995); h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}
/// smooth value noise in 0–1 with features about `size` px across
pub fn noise(x: f32, y: f32, size: f32, seed: u32) -> f32 {
    let (fx, fy) = (x / size.max(1.0), y / size.max(1.0));
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let (tx, ty) = (fx - ix as f32, fy - iy as f32);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let a = hash(ix, iy, seed) + (hash(ix + 1, iy, seed) - hash(ix, iy, seed)) * sx;
    let b = hash(ix, iy + 1, seed) + (hash(ix + 1, iy + 1, seed) - hash(ix, iy + 1, seed)) * sx;
    a + (b - a) * sy
}
/// the step offset textures give one pixel at object coordinates u, v
pub fn texture_step(t: &[Texture], u: i32, v: i32, seed: u32) -> i8 {
    let mut s = 0i8;
    for (k, tx) in t.iter().enumerate() {
        let seed = seed.wrapping_add(k as u32 * 7919);
        s += match *tx {
            Texture::Grain { size, amount } => {
                let c = size.max(2) as i32;
                let h = hash(u.div_euclid(c), v.div_euclid(c), seed);
                if h < amount { -1 } else if h > 1.0 - amount * 0.35 { 1 } else { 0 }
            }
            Texture::Streaks { len, amount } => {
                let col = u.div_euclid(2);
                let l = len.max(2) as i32;
                let off = (hash(col, 0, seed) * l as f32) as i32;
                let run = (v + off).div_euclid(l);
                let h = hash(col, run, seed ^ 0x55);
                // a run fades out toward its end: the lower part of each run is drawn
                let pos = (v + off).rem_euclid(l) as f32 / l as f32;
                if h < amount && pos < 0.4 + 0.6 * hash(col, run, seed ^ 0xaa) && u.rem_euclid(2) == 0 { -1 } else { 0 }
            }
            Texture::Patches { size, amount } => {
                let n = noise(u as f32, v as f32, size.max(3) as f32, seed);
                if n < amount * 0.5 { -1 } else if n > 1.0 - amount * 0.35 { 1 } else { 0 }
            }
            Texture::Courses { w, h } => {
                let (cw, ch) = (w.max(2) as i32, h.max(2) as i32);
                let row = v.div_euclid(ch);
                let shift = if row.rem_euclid(2) == 1 { cw / 2 } else { 0 };
                if v.rem_euclid(ch) == ch - 1 || (u + shift).rem_euclid(cw) == cw - 1 { -1 } else { 0 }
            }
        };
    }
    s
}

/// 3 × 5 glyphs, rows top to bottom; an unknown character draws as a space
const FONT: [(char, &str); 46] = [
    ('A', "010101111101101"), ('B', "110101110101110"), ('C', "011100100100011"), ('D', "110101101101110"),
    ('E', "111100110100111"), ('F', "111100110100100"), ('G', "011100101101011"), ('H', "101101111101101"),
    ('I', "111010010010111"), ('J', "001001001101010"), ('K', "101101110101101"), ('L', "100100100100111"),
    ('M', "101111111101101"), ('N', "110101101101101"), ('O', "010101101101010"), ('P', "110101110100100"),
    ('Q', "010101101110011"), ('R', "110101110101101"), ('S', "011100010001110"), ('T', "111010010010010"),
    ('U', "101101101101111"), ('V', "101101101101010"), ('W', "101101111111101"), ('X', "101101010101101"),
    ('Y', "101101010010010"), ('Z', "111001010100111"), ('0', "111101101101111"), ('1', "010110010010111"),
    ('2', "110001010100111"), ('3', "110001010001110"), ('4', "101101111001001"), ('5', "111100110001110"),
    ('6', "011100111101111"), ('7', "111001010010010"), ('8', "111101111101111"), ('9', "111101111001110"),
    ('-', "000000111000000"), ('+', "000010111010000"), ('.', "000000000000010"), (':', "000010000010000"),
    ('!', "010010010000010"), ('?', "110001010000010"), ('/', "001001010100100"), ('*', "101010101000000"),
    ('#', "101111101111101"), ('=', "000111000111000"),
];

impl<'s> Frame<'s> {
    /// text in a 3 × 5 pixel font at `scale` px per font pixel, one column of space between letters;
    /// `vertical` stacks the letters downward. Returns the width and height drawn.
    pub fn text(&mut self, id: u16, x: i32, y: i32, s: &str, scale: i32, vertical: bool, form: Form) -> (i32, i32) {
        let sc = scale.max(1);
        let (mut cx, mut cy) = (x, y);
        for ch in s.chars() {
            let ch = ch.to_ascii_uppercase();
            if let Some((_, bits)) = FONT.iter().find(|(c, _)| *c == ch) {
                for (k, b) in bits.bytes().enumerate() {
                    if b == b'1' { self.rect(id, cx + (k % 3) as i32 * sc, cy + (k / 3) as i32 * sc, sc, sc, form); }
                }
            }
            if vertical { cy += 6 * sc; } else { cx += 4 * sc; }
        }
        if vertical { (3 * sc, cy - y - sc) } else { (cx - x - sc, 5 * sc) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn noise_is_smooth_and_in_range() {
        let a = noise(10.0, 10.0, 8.0, 1);
        let b = noise(10.5, 10.0, 8.0, 1);
        assert!((0.0..=1.0).contains(&a) && (a - b).abs() < 0.15, "{a} {b}");
    }
    #[test]
    fn font_glyphs_are_fifteen_bits() { assert!(FONT.iter().all(|(_, b)| b.len() == 15)); }
}

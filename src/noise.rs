//! Deterministic gradient noise and a tiny PRNG.

const GRAD: [(f32, f32); 16] = [
    (1.0, 0.0),
    (0.92388, 0.38268),
    (0.70711, 0.70711),
    (0.38268, 0.92388),
    (0.0, 1.0),
    (-0.38268, 0.92388),
    (-0.70711, 0.70711),
    (-0.92388, 0.38268),
    (-1.0, 0.0),
    (-0.92388, -0.38268),
    (-0.70711, -0.70711),
    (-0.38268, -0.92388),
    (0.0, -1.0),
    (0.38268, -0.92388),
    (0.70711, -0.70711),
    (0.92388, -0.38268),
];

#[inline]
fn mix(mut h: u32) -> u32 {
    h ^= h >> 16;
    h = h.wrapping_mul(0x7FEB_352D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x846C_A68B);
    h ^ (h >> 16)
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// 2D gradient (Perlin-style) noise in about [-1, 1], standard deviation ~0.3.
pub fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (ix, iy) = (xf as i32, yf as i32);
    let (fx, fy) = (x - xf, y - yf);
    let s = mix(seed ^ 0x9E37_79B9);
    let corner = |i: i32, j: i32| {
        let h = mix(ix.wrapping_add(i) as u32 ^ mix(iy.wrapping_add(j) as u32 ^ s));
        let (gx, gy) = GRAD[(h >> 28) as usize];
        gx * (fx - i as f32) + gy * (fy - j as f32)
    };
    let (u, v) = (fade(fx), fade(fy));
    let a = corner(0, 0) + u * (corner(1, 0) - corner(0, 0));
    let b = corner(0, 1) + u * (corner(1, 1) - corner(0, 1));
    (a + v * (b - a)) * 1.4
}

/// Fractal sum of `octaves` noise layers (rotated between octaves to hide the
/// lattice), normalised so its standard deviation is ~0.2.
pub fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut x, mut y) = (x, y);
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += amp * noise(x, y, seed.wrapping_add(o.wrapping_mul(0x632B_E5AB)));
        norm += amp;
        amp *= 0.5;
        let nx = 1.6 * x - 1.2 * y + 17.3;
        let ny = 1.2 * x + 1.6 * y - 9.1;
        x = nx;
        y = ny;
    }
    sum / norm
}

/// A field of soft round bumps, one at a random spot in every lattice cell.
/// Smooth everywhere (no creases), so raking light shows rounded grains.
pub fn bumps(x: f32, y: f32, seed: u32) -> f32 {
    let (xf, yf) = (x.floor(), y.floor());
    let (ix, iy) = (xf as i32, yf as i32);
    let (fx, fy) = (x - xf, y - yf);
    let s = mix(seed ^ 0x27D4_EB2F);
    let mut sum = 0.0;
    for j in -1..=1 {
        for i in -1..=1 {
            let h = mix(ix.wrapping_add(i) as u32 ^ mix(iy.wrapping_add(j) as u32 ^ s));
            let px = i as f32 + (h & 0xFF) as f32 / 255.0;
            let py = j as f32 + ((h >> 8) & 0xFF) as f32 / 255.0;
            let amp = 0.5 + ((h >> 16) & 0xFF) as f32 / 510.0;
            let d2 = (px - fx).powi(2) + (py - fy).powi(2);
            sum += amp * (-6.0 * d2).exp();
        }
    }
    sum
}

/// SplitMix64: small, fast, deterministic.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in [0, 1).
    pub fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
}

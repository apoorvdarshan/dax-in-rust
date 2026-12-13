//! Cold-press watercolour paper: a height field and raking light across it.

use crate::geom::{v2, V2};
use crate::noise::{bumps, fbm, noise};
use crate::paint::{par_rows, UNITS};

pub struct Paper {
    /// Surface height per pixel, 0 (valley) ..= 1 (peak), mean 0.5.
    pub height: Vec<f32>,
    /// Brightness multiplier from light raking across the bumps (mean ~1).
    pub light: Vec<f32>,
}

/// Height of the paper at `p` (canvas units). The grain runs diagonally,
/// rising to the right, and drifts a little across the sheet.
fn surface(p: V2, seed: u32) -> f32 {
    let ang = 0.70 + 0.25 * noise(p.x * 0.01, p.y * 0.01, seed ^ 0x51);
    let (s, c) = ang.sin_cos();
    // Warp first so the grains don't sit on a lattice.
    let q = p + v2(noise(p.x * 0.16, p.y * 0.16, seed ^ 0x61), noise(p.x * 0.16, p.y * 0.16, seed ^ 0x62)) * 0.8;
    let u = q.x * c - q.y * s; // along the grain
    let v = q.x * s + q.y * c; // across it
    // Soft grains, a little longer along the grain, on a gently swelling sheet.
    let big = bumps(u / 3.0, v / 1.8, seed);
    let round = bumps(p.x / 2.1, p.y / 2.1, seed ^ 0x5A5A);
    let small = bumps(u / 1.4, v / 1.0, seed ^ 0x3C3C);
    let swell = fbm(p.x * 0.09, p.y * 0.09, 3, seed ^ 0x777);
    big + 0.6 * round + 0.4 * small + swell
}

fn mean_sd(v: &[f32]) -> (f32, f32) {
    let n = v.len() as f64;
    let m = v.iter().map(|&x| x as f64).sum::<f64>() / n;
    let var = v.iter().map(|&x| (x as f64 - m).powi(2)).sum::<f64>() / n;
    (m as f32, var.sqrt().max(1e-9) as f32)
}

impl Paper {
    pub fn new(n: usize, seed: u32) -> Paper {
        let unit = UNITS / n as f32;
        let mut height = vec![0.0f32; n * n];
        par_rows(&mut height, n, |y, row| {
            for (x, h) in row.iter_mut().enumerate() {
                *h = surface(v2((x as f32 + 0.5) * unit, (y as f32 + 0.5) * unit), seed);
            }
        });
        let (mean, sd) = mean_sd(&height);
        for h in &mut height {
            *h = (0.5 + 0.17 * (*h - mean) / sd).clamp(0.0, 1.0);
        }

        // Light comes from the upper left, low over the sheet.
        let (lx, ly, lz) = (-0.5f32, -0.62f32, 0.6f32);
        let relief = 2.2;
        let mut light = vec![0.0f32; n * n];
        par_rows(&mut light, n, |y, row| {
            let (ym, yp) = (y.saturating_sub(1), (y + 1).min(n - 1));
            for (x, l) in row.iter_mut().enumerate() {
                let (xm, xp) = (x.saturating_sub(1), (x + 1).min(n - 1));
                let hx = (height[y * n + xp] - height[y * n + xm]) / ((xp - xm) as f32 * unit);
                let hy = (height[yp * n + x] - height[ym * n + x]) / ((yp - ym) as f32 * unit);
                let (nx, ny) = (-hx * relief, -hy * relief);
                *l = (nx * lx + ny * ly + lz) / (nx * nx + ny * ny + 1.0).sqrt();
            }
        });
        let (lm, ls) = mean_sd(&light);
        for (l, h) in light.iter_mut().zip(&height) {
            let shade = ((*l - lm) / ls).clamp(-3.0, 3.0);
            *l = 1.0 + 0.14 * shade - 0.12 * (0.5 - h);
        }
        Paper { height, light }
    }
}

//! The canvas and the watercolour model.
//!
//! Every layer is a glaze: pigment multiplies the light that comes back from
//! the paper (Beer-Lambert in linear light), so washes darken and mix the way
//! transparent watercolour does. A wash is shaped by a signed distance field and
//! picks up the usual watercolour artefacts: wobbly edges, a dark rim where
//! pigment collects as it dries, uneven pigment flow, granulation in the
//! paper's valleys and dry-brush skips.

use crate::geom::{smoothstep, v2, Rect, V2};
use crate::noise::{fbm, noise};
use crate::paper::Paper;

/// The canvas is always 200 x 200 units, whatever its pixel size.
pub const UNITS: f32 = 200.0;

/// Bare paper colour (sRGB, before the paper texture is lit).
const PAPER: [f32; 3] = [186.0, 183.0, 181.0];

pub fn srgb_to_lin(c: f32) -> f32 {
    let c = c / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

pub fn lin_to_srgb(l: f32) -> f32 {
    let l = l.clamp(0.0, 1.0);
    255.0 * if l <= 0.003_130_8 { l * 12.92 } else { 1.055 * l.powf(1.0 / 2.4) - 0.055 }
}

/// Runs `f(row_index, row)` over every row of `data`, spread across all cores.
pub fn par_rows<T: Send>(data: &mut [T], width: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut buckets: Vec<Vec<(usize, &mut [T])>> = (0..threads).map(|_| Vec::new()).collect();
    for (y, row) in data.chunks_mut(width).enumerate() {
        buckets[y % threads].push((y, row));
    }
    let f = &f;
    std::thread::scope(|s| {
        for bucket in buckets {
            s.spawn(move || {
                for (y, row) in bucket {
                    f(y, row);
                }
            });
        }
    });
}

/// One layer of transparent pigment.
pub struct Wash<'a> {
    /// Signed distance to the wash outline (negative inside), in canvas units.
    pub shape: &'a (dyn Fn(V2) -> f32 + Sync),
    /// Where the shape lives (wobble and softness are added on top).
    pub bounds: Rect,
    /// What the pigment looks like on bare paper at density 1 (sRGB 0..255).
    pub color: [f32; 3],
    pub density: f32,
    /// Feathering of the edge, in units.
    pub soft: f32,
    /// Extra pigment where the wash dried at its edge, and how far in it reaches.
    pub rim: f32,
    pub rim_width: f32,
    /// How far the edge wanders (about one standard deviation, in units).
    pub wobble: f32,
    pub wobble_freq: f32,
    /// Uneven pigment flow inside the wash.
    pub mottle: f32,
    pub mottle_freq: f32,
    /// Pigment settling into the paper's valleys.
    pub grain: f32,
    /// Directional brush marks.
    pub streak: f32,
    pub streak_angle: f32,
    /// Fraction of the paper's valleys a dry brush skips (0 = none).
    pub dry: f32,
    pub seed: u32,
    /// Optional per-point multiplier on the amount of pigment.
    pub modulate: Option<&'a (dyn Fn(V2) -> f32 + Sync)>,
}

impl<'a> Wash<'a> {
    pub fn new(shape: &'a (dyn Fn(V2) -> f32 + Sync), bounds: Rect, color: [f32; 3]) -> Self {
        Wash {
            shape,
            bounds,
            color,
            density: 1.0,
            soft: 0.45,
            rim: 0.35,
            rim_width: 1.2,
            wobble: 0.5,
            wobble_freq: 0.09,
            mottle: 0.2,
            mottle_freq: 0.07,
            grain: 0.3,
            streak: 0.0,
            streak_angle: 0.0,
            dry: 0.0,
            seed: 1,
            modulate: None,
        }
    }
}

pub struct Canvas {
    pub n: usize,
    /// Canvas units per pixel.
    pub unit: f32,
    /// Linear RGB.
    px: Vec<[f32; 3]>,
    paper: [f32; 3],
}

fn paper_color(p: V2) -> [f32; 3] {
    let lum = 1.0 + 0.035 * crate::geom::gauss(p, v2(200.0, 0.0), 120.0) + 0.06 * fbm(p.x * 0.012, p.y * 0.012, 2, 0x5EED);
    let warm = 0.014 * (p.x + p.y - 200.0) / 200.0;
    [PAPER[0] * lum * (1.0 + warm), PAPER[1] * lum, PAPER[2] * lum * (1.0 - warm)]
}

impl Canvas {
    pub fn new(n: usize) -> Canvas {
        let unit = UNITS / n as f32;
        let mut px = vec![[0.0f32; 3]; n * n];
        par_rows(&mut px, n, |y, row| {
            for (x, c) in row.iter_mut().enumerate() {
                let col = paper_color(v2((x as f32 + 0.5) * unit, (y as f32 + 0.5) * unit));
                *c = col.map(srgb_to_lin);
            }
        });
        Canvas { n, unit, px, paper: PAPER.map(srgb_to_lin) }
    }

    fn px_range(&self, r: Rect) -> (usize, usize, usize, usize) {
        let lo = |u: f32| ((u / self.unit).floor().max(0.0) as usize).min(self.n);
        let hi = |u: f32| ((u / self.unit).ceil().max(0.0) as usize).min(self.n);
        (lo(r.x0), hi(r.x1), lo(r.y0), hi(r.y1))
    }

    pub fn wash(&mut self, paper: &Paper, w: &Wash) {
        let ln_t: [f32; 3] =
            std::array::from_fn(|k| (srgb_to_lin(w.color[k]) / self.paper[k]).clamp(1e-4, 1.0).ln());
        let reach = w.soft + w.wobble * 3.0 + 0.5;
        let (x0, x1, y0, y1) = self.px_range(w.bounds.grow(reach));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let (n, unit) = (self.n, self.unit);
        let (sa, ca) = w.streak_angle.sin_cos();
        let rows = &mut self.px[y0 * n..y1 * n];
        par_rows(rows, n, |ry, row| {
            let y = ry + y0;
            let py = (y as f32 + 0.5) * unit;
            for x in x0..x1 {
                let p = v2((x as f32 + 0.5) * unit, py);
                let q = if w.wobble > 0.0 {
                    let f = w.wobble_freq;
                    let off = v2(fbm(p.x * f, p.y * f, 3, w.seed ^ 0xA1), fbm(p.x * f, p.y * f, 3, w.seed ^ 0xB2));
                    p + off * (w.wobble * 4.0)
                } else {
                    p
                };
                let d = (w.shape)(q);
                if d >= w.soft {
                    continue;
                }
                let h = paper.height[y * n + x];
                let mut cover = smoothstep(w.soft, -w.soft, d);
                let mut dens = w.density;
                if w.rim > 0.0 {
                    dens *= 1.0 + w.rim * (-(-d).max(0.0) / w.rim_width).exp();
                }
                if w.mottle > 0.0 {
                    let m = fbm(p.x * w.mottle_freq, p.y * w.mottle_freq, 3, w.seed ^ 0xC3);
                    dens *= (1.0 + w.mottle * 4.0 * m).max(0.0);
                }
                if w.grain > 0.0 {
                    dens *= 1.0 + w.grain * (0.5 - h) * 2.0;
                }
                if w.streak > 0.0 {
                    let u = p.x * ca + p.y * sa;
                    let v = p.y * ca - p.x * sa;
                    dens *= (1.0 + w.streak * 3.0 * noise(u * 0.12, v * 0.9, w.seed ^ 0xD4)).max(0.0);
                }
                if w.dry > 0.0 {
                    let t = h + 0.3 * noise(p.x * 0.9, p.y * 0.9, w.seed ^ 0xE5);
                    cover *= smoothstep(w.dry - 0.06, w.dry + 0.06, t);
                }
                if let Some(m) = w.modulate {
                    cover *= m(p);
                }
                let a = dens * cover;
                if a > 0.0 {
                    let c = &mut row[x];
                    for k in 0..3 {
                        c[k] *= (a * ln_t[k]).exp();
                    }
                }
            }
        });
    }

    /// Lights the paper texture over the paint and converts to 8-bit sRGB.
    pub fn finish(&self, paper: &Paper) -> Vec<u8> {
        let mut out = vec![0u8; self.n * self.n * 3];
        for (i, (c, l)) in self.px.iter().zip(&paper.light).enumerate() {
            for k in 0..3 {
                out[i * 3 + k] = lin_to_srgb(c[k] * l).round() as u8;
            }
        }
        out
    }
}

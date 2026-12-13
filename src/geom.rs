//! 2D vectors, splines and signed distance fields.

use crate::paint::par_rows;
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

pub const fn v2(x: f32, y: f32) -> V2 {
    V2 { x, y }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v2(self.x + o.x, self.y + o.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v2(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, k: f32) -> V2 {
        v2(self.x * k, self.y * k)
    }
}

impl V2 {
    pub fn dot(self, o: V2) -> f32 {
        self.x * o.x + self.y * o.y
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l > 0.0 { self * (1.0 / l) } else { self }
    }
    /// Perpendicular (rotated 90 degrees).
    pub fn perp(self) -> V2 {
        v2(-self.y, self.x)
    }
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Soft round blob: 1 at `c`, falling off over radius `r`.
pub fn gauss(p: V2, c: V2, r: f32) -> f32 {
    let d = p - c;
    (-d.dot(d) / (r * r)).exp()
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    pub fn around(pts: impl IntoIterator<Item = V2>) -> Rect {
        let mut r = Rect { x0: f32::MAX, y0: f32::MAX, x1: f32::MIN, y1: f32::MIN };
        for p in pts {
            r.x0 = r.x0.min(p.x);
            r.y0 = r.y0.min(p.y);
            r.x1 = r.x1.max(p.x);
            r.y1 = r.y1.max(p.y);
        }
        r
    }
    pub fn grow(self, m: f32) -> Rect {
        Rect { x0: self.x0 - m, y0: self.y0 - m, x1: self.x1 + m, y1: self.y1 + m }
    }
    pub fn contains(&self, p: V2) -> bool {
        p.x >= self.x0 && p.x <= self.x1 && p.y >= self.y0 && p.y <= self.y1
    }
}

fn catmull(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let (t2, t3) = (t * t, t * t * t);
    0.5 * (2.0 * p1
        + (p2 - p0) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3)
}

/// Smooth closed outline through `pts` (Catmull-Rom), `sub` samples per span.
pub fn smooth_closed(pts: &[(f32, f32)], sub: usize) -> Vec<V2> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n * sub);
    for i in 0..n {
        let (p0, p1, p2, p3) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n], pts[(i + 2) % n]);
        for k in 0..sub {
            let t = k as f32 / sub as f32;
            out.push(v2(catmull(p0.0, p1.0, p2.0, p3.0, t), catmull(p0.1, p1.1, p2.1, p3.1, t)));
        }
    }
    out
}

/// Smooth open path through (x, y, width) control points.
pub fn smooth_open(pts: &[(f32, f32, f32)], sub: usize) -> (Vec<V2>, Vec<f32>) {
    let n = pts.len() as isize;
    let get = |i: isize| pts[i.clamp(0, n - 1) as usize];
    let (mut ps, mut ws) = (Vec::new(), Vec::new());
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for k in 0..sub {
            let t = k as f32 / sub as f32;
            ps.push(v2(catmull(p0.0, p1.0, p2.0, p3.0, t), catmull(p0.1, p1.1, p2.1, p3.1, t)));
            ws.push(catmull(p0.2, p1.2, p2.2, p3.2, t).max(0.0));
        }
    }
    let last = get(n - 1);
    ps.push(v2(last.0, last.1));
    ws.push(last.2);
    (ps, ws)
}

/// Signed distance from `p` to a closed polygon (negative inside).
pub fn polygon_sdf(pts: &[V2], p: V2) -> f32 {
    let mut d2 = f32::MAX;
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[j], pts[i]);
        let e = b - a;
        let w = p - a;
        let t = (w.dot(e) / e.dot(e).max(1e-12)).clamp(0.0, 1.0);
        let q = w - e * t;
        d2 = d2.min(q.dot(q));
        if (b.y > p.y) != (a.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
        j = i;
    }
    if inside { -d2.sqrt() } else { d2.sqrt() }
}

/// Signed distance to a variable-width open path (negative inside the stroke).
pub fn path_sdf(pts: &[V2], half_w: &[f32], p: V2) -> f32 {
    let mut best = f32::MAX;
    for i in 0..pts.len() - 1 {
        let a = pts[i];
        let e = pts[i + 1] - a;
        let w = p - a;
        let t = (w.dot(e) / e.dot(e).max(1e-12)).clamp(0.0, 1.0);
        best = best.min((w - e * t).len() - lerp(half_w[i], half_w[i + 1], t));
    }
    best
}

/// A distance field baked onto a regular grid and sampled bilinearly.
pub struct Field {
    x0: f32,
    y0: f32,
    inv: f32,
    w: usize,
    h: usize,
    data: Vec<f32>,
}

impl Field {
    pub fn bake(bounds: Rect, step: f32, f: impl Fn(V2) -> f32 + Sync) -> Field {
        let w = ((bounds.x1 - bounds.x0) / step).ceil() as usize + 2;
        let h = ((bounds.y1 - bounds.y0) / step).ceil() as usize + 2;
        let mut data = vec![0.0f32; w * h];
        par_rows(&mut data, w, |j, row| {
            for (i, v) in row.iter_mut().enumerate() {
                *v = f(v2(bounds.x0 + i as f32 * step, bounds.y0 + j as f32 * step));
            }
        });
        Field { x0: bounds.x0, y0: bounds.y0, inv: 1.0 / step, w, h, data }
    }

    pub fn at(&self, p: V2) -> f32 {
        let gx = (p.x - self.x0) * self.inv;
        let gy = (p.y - self.y0) * self.inv;
        let cx = gx.clamp(0.0, (self.w - 1) as f32 - 0.001);
        let cy = gy.clamp(0.0, (self.h - 1) as f32 - 0.001);
        // Outside the grid we are far from the shape anyway; keep growing.
        let outside = ((gx - cx).abs() + (gy - cy).abs()) / self.inv;
        let (ix, iy) = (cx as usize, cy as usize);
        let (fx, fy) = (cx - ix as f32, cy - iy as f32);
        let i = iy * self.w + ix;
        let top = lerp(self.data[i], self.data[i + 1], fx);
        let bottom = lerp(self.data[i + self.w], self.data[i + self.w + 1], fx);
        lerp(top, bottom, fy) + outside
    }
}

/// A closed shape: smoothed outline with a cached distance field.
pub struct Shape {
    field: Field,
    pub bounds: Rect,
}

impl Shape {
    pub fn new(pts: &[(f32, f32)]) -> Shape {
        let poly = smooth_closed(pts, 6);
        let bounds = Rect::around(poly.iter().copied());
        let field = Field::bake(bounds.grow(14.0), 0.4, |p| polygon_sdf(&poly, p));
        Shape { field, bounds }
    }
    pub fn d(&self, p: V2) -> f32 {
        self.field.at(p)
    }
}

/// A brush line: smoothed path with a width profile.
pub struct Line {
    pts: Vec<V2>,
    half_w: Vec<f32>,
    pub bounds: Rect,
}

impl Line {
    /// Control points are (x, y, full width).
    pub fn new(ctrl: &[(f32, f32, f32)]) -> Line {
        let (pts, w) = smooth_open(ctrl, 12);
        let half_w: Vec<f32> = w.iter().map(|w| w * 0.5).collect();
        let max_w = half_w.iter().copied().fold(0.0, f32::max);
        let bounds = Rect::around(pts.iter().copied()).grow(max_w);
        Line { pts, half_w, bounds }
    }
    pub fn d(&self, p: V2) -> f32 {
        path_sdf(&self.pts, &self.half_w, p)
    }
}

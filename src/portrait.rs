//! The portrait: every wash and stroke, in canvas units (0..200, y down).
//! Shapes were traced by eye from the original 200 x 200 picture.

use crate::geom::{gauss, smoothstep, v2, Line, Shape, V2};
use crate::noise::{fbm, Rng};
use crate::paint::{Canvas, Wash};
use crate::paper::Paper;

/// Outline points; integers and decimals both welcome.
macro_rules! pts {
    ($(($x:expr, $y:expr)),* $(,)?) => { &[$(($x as f32, $y as f32)),*] };
}
/// Brush path points: (x, y, width).
macro_rules! wpts {
    ($(($x:expr, $y:expr, $w:expr)),* $(,)?) => { &[$(($x as f32, $y as f32, $w as f32)),*] };
}

const SEED: u32 = 0x7D4;

// Pigments: how each looks on bare paper at density 1 (sRGB).
const SKIN: [f32; 3] = [175.0, 150.0, 133.0];
const NECK: [f32; 3] = [170.0, 141.0, 122.0];
const SIENNA: [f32; 3] = [178.0, 153.0, 139.0];
const UMBER: [f32; 3] = [176.0, 156.0, 145.0];
const TAN: [f32; 3] = [182.0, 166.0, 156.0];
const LIP: [f32; 3] = [160.0, 145.0, 138.0];
const TEETH: [f32; 3] = [165.0, 152.0, 146.0];
const BEARD: [f32; 3] = [47.0, 48.0, 53.0];
const BEARD_HALO: [f32; 3] = [128.0, 122.0, 122.0];
const MOUTH_GREY: [f32; 3] = [112.0, 108.0, 108.0];
const BLUE: [f32; 3] = [62.0, 110.0, 160.0];
const COLLAR: [f32; 3] = [130.0, 128.0, 124.0];
const SHOULDER: [f32; 3] = [128.0, 128.0, 134.0];
const NECK_EDGE: [f32; 3] = [128.0, 116.0, 110.0];
const EYE: [f32; 3] = [72.0, 46.0, 40.0];
const INK: [f32; 3] = [40.0, 32.0, 32.0];
const NAVY: [f32; 3] = [26.0, 36.0, 82.0];

pub fn render(n: usize) -> Vec<u8> {
    let paper = Paper::new(n, SEED);
    let mut canvas = Canvas::new(n);
    let face = Face::new();
    skin(&mut canvas, &paper, &face);
    shirt(&mut canvas, &paper);
    beard(&mut canvas, &paper, &face);
    mouth_marks(&mut canvas, &paper);
    linework(&mut canvas, &paper);
    canvas.finish(&paper)
}

struct Face {
    head: Shape,
    neck: Shape,
    teeth: Shape,
    mouth: Shape,
    lip: Shape,
    beard: Shape,
}

impl Face {
    fn new() -> Face {
        Face {
            head: Shape::new(HEAD),
            neck: Shape::new(NECK_OUTLINE),
            teeth: Shape::new(TEETH_OUTLINE),
            mouth: Shape::new(MOUTH),
            lip: Shape::new(LIP_OUTLINE),
            beard: Shape::new(BEARD_OUTLINE),
        }
    }
}

fn skin(c: &mut Canvas, paper: &Paper, f: &Face) {
    // Base wash over the head, leaving the teeth as bare paper.
    let face = |p: V2| f.head.d(p).max(-f.teeth.d(p));
    let lighter = |p: V2| 1.05 - 0.2 * gauss(p, v2(98.0, 50.0), 20.0);
    c.wash(paper, &Wash {
        rim: 0.3,
        rim_width: 2.5,
        wobble: 0.5,
        mottle: 0.12,
        mottle_freq: 0.05,
        grain: 0.4,
        streak: 0.1,
        streak_angle: -0.62,
        seed: 11,
        modulate: Some(&lighter),
        ..Wash::new(&face, f.head.bounds, SKIN)
    });

    let ear = Shape::new(EAR_FILL);
    c.wash(paper, &Wash { density: 0.55, soft: 0.8, seed: 12, ..Wash::new(&|p: V2| ear.d(p), ear.bounds, SKIN) });

    c.wash(paper, &Wash {
        rim: 0.3,
        wobble: 0.6,
        mottle: 0.15,
        grain: 0.45,
        streak: 0.15,
        streak_angle: 1.45,
        density: 1.05,
        seed: 13,
        ..Wash::new(&|p: V2| f.neck.d(p), f.neck.bounds, NECK)
    });

    // Warm shadows dropped in while the skin was still damp: soft edges.
    for (i, (pts, color, density, soft)) in SHADOWS.iter().enumerate() {
        let s = Shape::new(pts);
        c.wash(paper, &Wash {
            density: *density,
            soft: *soft,
            rim: 0.15,
            rim_width: 2.0,
            wobble: 1.0,
            wobble_freq: 0.07,
            mottle: 0.2,
            mottle_freq: 0.09,
            grain: 0.5,
            seed: 20 + i as u32,
            ..Wash::new(&|p: V2| s.d(p), s.bounds, *color)
        });
    }

    c.wash(paper, &Wash {
        density: 0.8,
        soft: 0.8,
        rim: 0.2,
        mottle: 0.25,
        mottle_freq: 0.2,
        seed: 40,
        ..Wash::new(&|p: V2| f.lip.d(p), f.lip.bounds, LIP)
    });
    c.wash(paper, &Wash {
        density: 0.5,
        soft: 0.8,
        rim: 0.0,
        mottle: 0.3,
        mottle_freq: 0.25,
        seed: 41,
        modulate: Some(&|p: V2| 1.0 - 0.75 * gauss(p, v2(115.0, 129.0), 6.5)),
        ..Wash::new(&|p: V2| f.teeth.d(p), f.teeth.bounds, TEETH)
    });
}

fn shirt(c: &mut Canvas, paper: &Paper) {
    let blue = Shape::new(SHIRT_BLUE);
    let thin_top = |p: V2| 0.05 + 0.95 * smoothstep(1.5, 9.0, p.y - (156.4 + 0.22 * p.x.max(0.0)));
    c.wash(paper, &Wash {
        modulate: Some(&thin_top),
        rim: 0.6,
        rim_width: 2.0,
        wobble: 0.5,
        mottle: 0.2,
        mottle_freq: 0.08,
        grain: 0.8,
        seed: 80,
        ..Wash::new(&|p: V2| blue.d(p), blue.bounds, BLUE)
    });
    let collar = Shape::new(SHIRT_COLLAR);
    c.wash(paper, &Wash {
        density: 1.0,
        rim: 0.4,
        mottle: 0.25,
        grain: 0.6,
        seed: 81,
        ..Wash::new(&|p: V2| collar.d(p), collar.bounds, COLLAR)
    });
    let top = Shape::new(SHOULDER_BAND);
    c.wash(paper, &Wash {
        density: 0.75,
        soft: 1.4,
        rim: 0.3,
        wobble: 0.8,
        mottle: 0.3,
        grain: 0.5,
        seed: 82,
        ..Wash::new(&|p: V2| top.d(p), top.bounds, SHOULDER)
    });
    let edge = Shape::new(NECK_EDGE_BAND);
    c.wash(paper, &Wash {
        density: 0.8,
        soft: 1.2,
        wobble: 0.6,
        mottle: 0.3,
        seed: 83,
        ..Wash::new(&|p: V2| edge.d(p), edge.bounds, NECK_EDGE)
    });
}

fn beard(c: &mut Canvas, paper: &Paper, f: &Face) {
    // Grey halo where the black bled into damp paper; it reaches a little into the mouth.
    let halo = |p: V2| (f.beard.d(p) - 1.6).max(-(f.mouth.d(p) + 2.0));
    c.wash(paper, &Wash {
        density: 0.55,
        soft: 1.6,
        rim: 0.2,
        wobble: 0.9,
        wobble_freq: 0.12,
        mottle: 0.3,
        mottle_freq: 0.1,
        grain: 0.4,
        seed: 50,
        ..Wash::new(&halo, f.beard.bounds, BEARD_HALO)
    });

    // Bare-paper flecks the brush skipped, plus fainter skips along the hair.
    let mut flecks: Vec<(Line, f32)> = WHITE_STREAKS.iter().map(|s| (Line::new(s), 1.0)).collect();
    let mut rng = Rng::new(0x5EED_BEA4);
    while flecks.len() < WHITE_STREAKS.len() + 30 {
        let p = v2(rng.range(56.0, 148.0), rng.range(100.0, 182.0));
        if f.beard.d(p) > -2.0 || f.mouth.d(p) < 1.5 {
            continue;
        }
        let dir = hair_dir(p);
        let (len, w) = (rng.range(2.5, 5.0), rng.range(0.5, 1.0));
        let (a, b) = (p - dir * (len * 0.5), p + dir * (len * 0.5));
        let strength = rng.range(0.35, 0.7);
        flecks.push((Line::new(&[(a.x, a.y, w * 0.3), (p.x, p.y, w), (b.x, b.y, w * 0.3)]), strength));
    }
    let unpainted = |p: V2| -> f32 {
        flecks
            .iter()
            .filter(|(l, _)| l.bounds.contains(p))
            .fold(1.0, |m, (l, s)| m.min(1.0 - s * (1.0 - smoothstep(-0.3, 0.3, l.d(p)))))
    };
    // The brush went round the grin roughly, not along a clean ellipse.
    let ragged_mouth = |p: V2| {
        let o = v2(fbm(p.x * 0.35, p.y * 0.35, 2, 53), fbm(p.x * 0.35, p.y * 0.35, 2, 54));
        f.mouth.d(p + o * 3.0)
    };
    let body = |p: V2| f.beard.d(p).max(-ragged_mouth(p));
    let patchy = |p: V2| {
        let mut k = 1.0 + 0.7 * fbm(p.x * 0.07, p.y * 0.07, 3, 51);
        for &(x, y, r, a) in GREY_PATCHES {
            k -= a * gauss(p, v2(x, y), r);
        }
        k.max(0.05) * unpainted(p)
    };
    c.wash(paper, &Wash {
        density: 1.0,
        soft: 0.6,
        rim: 0.25,
        wobble: 0.7,
        wobble_freq: 0.11,
        mottle: 0.0,
        grain: 0.2,
        seed: 52,
        modulate: Some(&patchy),
        ..Wash::new(&body, f.beard.bounds, BEARD)
    });

    // Hair: short dark strokes following the growth, crowding the ragged edges.
    let mut rng = Rng::new(0xBEA4D);
    let mut placed = 0u32;
    while placed < 80 {
        let p = v2(rng.range(54.0, 150.0), rng.range(97.0, 184.0));
        let d = f.beard.d(p);
        if d > 0.6 || d < -4.0 || f.mouth.d(p) < 0.8 {
            continue;
        }
        let dir = hair_dir(p);
        let len = rng.range(2.0, 5.0);
        let w = rng.range(0.6, 1.3);
        let a = p - dir * (len * 0.5);
        let b = p + dir * (len * 0.5);
        let mid = (a + b) * 0.5 + dir.perp() * (rng.range(-0.25, 0.25) * len);
        let hair = Line::new(&[(a.x, a.y, w * 0.3), (mid.x, mid.y, w), (b.x, b.y, w * 0.2)]);
        let density = rng.range(0.25, 0.55);
        c.wash(paper, &Wash {
            density,
            soft: 0.35,
            rim: 0.2,
            rim_width: 0.6,
            wobble: 0.0,
            mottle: 0.0,
            grain: 0.3,
            seed: 60 + placed,
            modulate: Some(&unpainted),
            ..Wash::new(&|q: V2| hair.d(q), hair.bounds, BEARD)
        });
        placed += 1;
    }
}

/// Grey brush marks inside the open mouth.
pub fn mouth_marks(c: &mut Canvas, paper: &Paper) {
    for (i, ctrl) in MOUTH_MARKS.iter().enumerate() {
        let l = Line::new(ctrl);
        c.wash(paper, &Wash {
            density: 0.7,
            soft: 0.4,
            rim: 0.2,
            wobble: 0.15,
            wobble_freq: 0.3,
            mottle: 0.3,
            mottle_freq: 0.3,
            seed: 90 + i as u32,
            ..Wash::new(&|p: V2| l.d(p), l.bounds, MOUTH_GREY)
        });
    }
}

/// Direction the beard hair grows at `p`.
fn hair_dir(p: V2) -> V2 {
    let mouth = v2(112.0, 128.0);
    if p.y < 124.0 && p.x > 70.0 {
        // Moustache: sweeps out and down from the middle of the lip.
        let side = if p.x < mouth.x { -1.0 } else { 1.0 };
        v2(side, 0.6).norm()
    } else {
        ((p - mouth).norm() * 0.5 + v2(0.0, 1.0)).norm()
    }
}

fn linework(c: &mut Canvas, paper: &Paper) {
    // (path, pigment, density, wobble)
    let lines: [(&[(f32, f32, f32)], [f32; 3], f32, f32); 6] = [
        (EYE_L, EYE, 1.05, 0.3),
        (EYE_R, EYE, 0.85, 0.3),
        (HEAD_LINE, INK, 0.9, 0.15),
        (EAR_L, INK, 1.0, 0.15),
        (EAR_R, INK, 1.0, 0.15),
        (COLLAR_LINE, NAVY, 1.0, 0.15),
    ];
    for (i, (ctrl, color, density, wobble)) in lines.into_iter().enumerate() {
        let l = Line::new(ctrl);
        c.wash(paper, &Wash {
            density,
            soft: 0.4,
            rim: 0.35,
            rim_width: 0.7,
            wobble,
            wobble_freq: 0.25,
            mottle: 0.15,
            mottle_freq: 0.3,
            grain: 0.3,
            seed: 70 + i as u32,
            ..Wash::new(&|p: V2| l.d(p), l.bounds, color)
        });
    }
}

// ------------------------------------------------------------------ shapes

const HEAD: &[(f32, f32)] = pts![
    (78, 14), (88, 11.2), (100, 10.4), (111, 10.8), (121, 13), (130, 17.5), (138, 23.5), (144, 31),
    (148.5, 40), (151.5, 50), (153.3, 62), (154.2, 75), (154.4, 88), (153.8, 100), (152.6, 112),
    (150.8, 122), (148.6, 132), (146, 145), (140, 160), (130, 174), (116, 182), (100, 180), (86, 172),
    (73, 158), (64, 141), (58, 124), (54.5, 110), (52, 100), (50.5, 88), (50, 75), (50.2, 62),
    (51.5, 50), (54.5, 40), (59.5, 30), (66.5, 21.5), (72, 17),
];

const NECK_OUTLINE: &[(f32, f32)] = pts![
    (60, 136), (68, 150), (80, 163), (94, 174), (108, 180), (120, 182), (121.5, 188), (121, 196),
    (120.5, 207), (46, 207), (45.6, 194), (46.2, 182), (48, 172), (51.5, 160), (55.5, 148),
];

const TEETH_OUTLINE: &[(f32, f32)] = pts![
    (100, 126.6), (107, 124.6), (115, 124.6), (122.5, 125.8), (128.4, 128.6), (130, 132.4),
    (127.5, 135.6), (121, 136.4), (114, 134.6), (108, 132.6), (102.6, 130.2),
];

const MOUTH: &[(f32, f32)] = pts![
    (95.6, 129), (100, 125.6), (107, 123.8), (115, 123.8), (123, 125), (129, 128), (131, 132.4),
    (128.4, 136.4), (122.6, 138.8), (119.4, 142.4), (112.6, 143.6), (105.4, 142.6), (99.6, 139.8),
    (95.8, 135.6), (94.6, 131.8),
];

const LIP_OUTLINE: &[(f32, f32)] = pts![
    (95.4, 131.2), (100.5, 129.8), (107, 132.2), (114, 135), (120.5, 137.8), (118.6, 141.8),
    (111.6, 143.2), (104.8, 141.8), (99.2, 138.6), (96, 135.4),
];

const BEARD_OUTLINE: &[(f32, f32)] = pts![
    (57, 99), (60, 101.5), (63.2, 106), (66.8, 110.8), (71, 114.6), (76, 113.2), (82, 111.6), (88, 111),
    (94, 110.6), (100, 109.6), (106, 109), (112, 109), (118, 110.4), (124, 112.4), (130, 115.4),
    (136, 119), (141, 123.4), (145, 128.4), (147.6, 134), (147.6, 141), (145.6, 149), (142, 157),
    (138, 165), (133, 172), (127, 177.6), (120, 180.8), (112, 181.4), (104, 180), (96, 176.4), (89, 171),
    (82, 164), (76, 157), (71, 150), (66, 142), (62, 133), (59, 124), (57.4, 115), (56.4, 106),
];

const EAR_FILL: &[(f32, f32)] = pts![
    (44.5, 93), (50.5, 92.5), (54.5, 98.5), (55.5, 108), (52.5, 116), (45.5, 119.5), (41, 117.5),
    (39, 110), (39.5, 100),
];

const SHIRT_BLUE: &[(f32, f32)] = pts![
    (-6, 156), (0, 156.4), (10, 157), (20, 159), (28, 161.6), (33.5, 163.8), (35, 168), (33.4, 174),
    (32, 182), (31.6, 192), (32, 207), (-6, 207),
];

const SHIRT_COLLAR: &[(f32, f32)] = pts![
    (30, 162), (36, 164.6), (41, 168.4), (44.6, 173), (46.6, 180), (47.6, 190), (48.2, 207), (32, 207),
    (31.4, 192), (31.8, 182), (33, 174), (33.6, 168),
];

const SHOULDER_BAND: &[(f32, f32)] = pts![
    (-6, 155.6), (10, 156.6), (20, 158.6), (28, 161.2), (36, 164.4), (41.5, 168.2), (45, 173),
    (46.8, 180), (44, 181), (41, 175), (36.5, 170.5), (29, 167), (20, 164.4), (10, 163), (-6, 162.6),
];

const NECK_EDGE_BAND: &[(f32, f32)] = pts![
    (43.5, 170), (46, 174), (47.6, 182), (48.4, 192), (48.8, 207), (43.6, 207), (43.2, 194),
    (42.6, 184), (41.6, 176),
];

/// Soft glazes over the skin: outline, pigment, density, edge softness.
const SHADOWS: &[(&[(f32, f32)], [f32; 3], f32, f32)] = &[
    // left side of the head
    (pts![(52.5, 44), (60.5, 41), (65.5, 52), (67.5, 70), (66, 88), (62, 102), (56, 107), (51.5, 97), (50.4, 80), (50.6, 60)], SIENNA, 0.85, 2.5),
    // top of the head
    (pts![(72, 17), (84, 11.6), (100, 10.4), (116, 11.8), (130, 17.5), (140, 25), (146, 34), (130, 32), (115, 28), (100, 27), (85, 29), (70, 33), (62, 32)], TAN, 0.6, 3.0),
    // top left
    (pts![(61, 27), (71, 17.5), (81, 14.8), (86, 21), (80, 31), (70, 39), (60.5, 44), (57, 37)], SIENNA, 0.7, 2.5),
    // top right
    (pts![(117, 17.5), (131, 21.5), (141.5, 30), (147.5, 42), (150, 56), (144, 62), (136.5, 56), (130, 44), (123.5, 31)], SIENNA, 0.8, 3.0),
    // right side
    (pts![(146, 62), (152.5, 66), (154, 95), (151, 110), (146.5, 100), (145, 80)], SIENNA, 0.6, 2.5),
    // nose
    (pts![(86.2, 82.2), (93, 80.6), (99, 82), (100.2, 87), (94, 90), (87.2, 89)], SIENNA, 0.8, 1.5),
    // left cheek
    (pts![(55.5, 86), (66, 85), (72.5, 96), (70, 108), (62, 108), (56, 100)], SIENNA, 0.7, 2.5),
    // brow
    (pts![(88, 46), (120, 44.5), (146, 47), (147, 53), (120, 52), (90, 53)], UMBER, 0.0, 2.5),
    // neck: left edge, under the beard, middle
    (pts![(46.5, 166), (54, 160), (58, 170), (58, 207), (46, 207), (45.8, 185)], UMBER, 0.25, 2.0),
    (pts![(58, 142), (66, 150), (78, 162), (92, 172), (108, 179), (104, 184), (88, 180), (72, 172), (62, 162), (56, 152)], UMBER, 0.7, 2.5),
    (pts![(64, 176), (72, 174), (76, 190), (74, 207), (64, 207), (62, 190)], UMBER, 0.45, 2.5),
];

/// Lighter, browner patches in the beard: x, y, radius, how much lighter.
const GREY_PATCHES: &[(f32, f32, f32, f32)] = &[
    (63.0, 127.0, 6.0, 0.55),
    (60.0, 108.0, 5.0, 0.6),
    (58.5, 118.0, 4.0, 0.45),
    (113.5, 116.5, 3.4, 0.6),
    (106.0, 118.5, 2.6, 0.4),
    (139.5, 134.0, 3.0, 0.55),
    (127.5, 131.0, 3.2, 0.55),
    (133.0, 141.0, 3.0, 0.35),
    (78.0, 150.0, 5.0, 0.25),
    (70.0, 120.0, 4.0, 0.2),
    (124.0, 118.0, 3.0, 0.3),
    (92.0, 118.0, 3.0, 0.2),
];

const WHITE_STREAKS: &[&[(f32, f32, f32)]] = &[
    wpts![(98.2, 142.4, 0.4), (98.6, 147, 1.3), (99.2, 153, 1.1), (99.6, 158.6, 0.6), (99.8, 161, 0.2)],
    wpts![(107.4, 158.6, 0.4), (107.8, 160.0, 1.4), (108.1, 161.4, 0.4)],
    wpts![(112.8, 166.0, 0.4), (113.1, 167.2, 1.3), (113.4, 168.4, 0.4)],
    wpts![(120.5, 169.4, 0.4), (120.8, 170.5, 1.2), (121.1, 171.6, 0.4)],
    wpts![(126.9, 163.5, 0.4), (127.2, 164.6, 1.2), (127.4, 165.7, 0.4)],
    wpts![(136.8, 151.4, 0.4), (137.0, 152.6, 1.1), (137.2, 153.8, 0.4)],
];

const MOUTH_MARKS: &[&[(f32, f32, f32)]] = &[
    wpts![(100.5, 129.5, 0.4), (108, 131.8, 1.0), (116, 134.3, 1.0), (124, 135.6, 0.8), (128.5, 134.6, 0.3)],
    wpts![(115.5, 125.0, 0.3), (116.0, 127.5, 1.2), (116.3, 130.0, 0.3)],
    wpts![(121.8, 126.0, 0.3), (122.2, 128.0, 1.0), (122.4, 130.5, 0.3)],
];

const HEAD_LINE: &[(f32, f32, f32)] =
    wpts![(59.2, 38.2, 0.4), (61.4, 33.4, 1.2), (64.6, 28, 1.5), (69.4, 22, 1.45), (73.6, 17.8, 1.2), (77.6, 15, 0.4)];
const EYE_L: &[(f32, f32, f32)] = wpts![
    (78, 66.6, 2.4), (81, 64.8, 4.0), (85, 63.8, 4.3), (90, 63.3, 4.3), (95, 63.4, 4.1), (100, 64.0, 3.8),
    (104, 65.6, 3.3), (106.5, 68.2, 2.6), (107.6, 70.4, 1.3),
];
const EYE_R: &[(f32, f32, f32)] = wpts![
    (131.2, 76.6, 1.4), (134, 75.6, 2.8), (139, 75.0, 3.3), (145, 75.6, 3.5), (149.6, 77.0, 3.6), (152.4, 78.6, 3.2),
    (153.6, 79.6, 1.8),
];
const EAR_L: &[(f32, f32, f32)] = wpts![
    (45.6, 92.8, 1.0), (43.6, 94.8, 2.0), (40.6, 99.4, 2.1), (38.9, 105, 2.0), (39.1, 111, 1.8), (40.3, 115.6, 1.4),
    (41.6, 118.6, 0.5),
];
const EAR_R: &[(f32, f32, f32)] = wpts![
    (155.6, 99.6, 1.0), (156.7, 102.8, 2.3), (156.8, 108, 2.4), (155.7, 114, 2.2), (153.9, 120, 1.9),
    (152.3, 125.4, 1.4), (151.2, 128.6, 0.5),
];
const COLLAR_LINE: &[(f32, f32, f32)] = wpts![
    (34.8, 171.6, 0.5), (33.3, 175, 1.3), (32.1, 181, 1.6), (31.6, 188, 1.6), (31.9, 195, 1.5), (32.6, 203, 1.4),
];

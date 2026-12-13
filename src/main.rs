//! Dax's profile picture, painted from nothing but code.
//!
//! No image assets and no crates: the paper, the pigment, the brush strokes
//! and the PNG encoder are all procedural and live in this crate.

mod geom;
mod noise;
mod paint;
mod paper;
mod png;
mod portrait;

use std::time::Instant;

fn main() {
    let mut size = 1000usize;
    let mut out = String::from("dax.png");
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-s" | "--size" => size = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage(2)),
            "-o" | "--out" => out = args.next().unwrap_or_else(|| usage(2)),
            "-h" | "--help" => usage(0),
            _ => usage(2),
        }
    }
    if !(16..=8192).contains(&size) {
        usage(2);
    }

    let start = Instant::now();
    let rgb = portrait::render(size);
    let png = png::encode(size as u32, size as u32, &rgb);
    std::fs::write(&out, &png).unwrap_or_else(|e| {
        eprintln!("could not write {out}: {e}");
        std::process::exit(1)
    });
    eprintln!("painted {out} ({size}x{size}, {} KB) in {:.2?}", png.len() / 1024, start.elapsed());
}

fn usage(code: i32) -> ! {
    eprintln!("usage: dax-in-rust [--size N] [--out FILE]   (defaults: 1000, dax.png)");
    std::process::exit(code)
}

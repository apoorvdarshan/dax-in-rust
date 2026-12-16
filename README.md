# dax-in-rust

A Rust program that paints [Dax’s (@thdxr)](https://x.com/thdxr) watercolour
profile picture from scratch, down to the paper grain. It uses only the Rust
standard library, even to encode the PNG.

| Original | Painted in Rust |
| :---: | :---: |
| <img src="original.png" width="380" alt="Dax’s original watercolour profile picture"> | <img src="dax.png" width="380" alt="The portrait rendered by dax-in-rust"> |

The shapes were traced by eye from the 200 × 200 original. The program never
reads either image above. It paints the portrait anew at the size you choose.

## Paint a copy

With Git and a Rust toolchain that supports the 2024 edition, run:

```sh
git clone https://github.com/apoorvdarshan/dax-in-rust.git
cd dax-in-rust
cargo run --release -- --size 400 --out pfp.png
```

Open `pfp.png` to see the 400 × 400 result. A fixed seed makes repeated renders
at the same size deterministic.

| Option | What it controls | Default |
| --- | --- | --- |
| `-s`, `--size` | Width and height in pixels, from 16 to 8192 | `1000` |
| `-o`, `--out` | Destination PNG path | `dax.png` |

Running `cargo run --release` with no options replaces the checked-in
`dax.png` with a fresh 1000 × 1000 render.

## How the watercolour works

- **[Paper](src/paper.rs)** builds a cold-press surface from elongated grains
  and lights it at a low angle from the upper left. The same surface tells
  the paint where pigment can settle.
- **[Paint](src/paint.rs)** layers transparent washes using the Beer–Lambert
  law in linear light. Pigment collects in the paper’s valleys and dries in
  dark rims along uneven edges. Dry-brush strokes leave gaps in the wash.
- **[Portrait](src/portrait.rs)** places the head, beard, shirt and line work
  on a 200 × 200 canvas. A brush path is a series of `(x, y, width)` points,
  with *y* increasing down the page. At the default size, one canvas unit
  spans five pixels.
- **[PNG writer](src/png.rs)** chooses a filter for each row, compresses the
  result with DEFLATE (LZ77 and dynamic Huffman codes), and computes CRC-32
  and Adler-32 checksums.

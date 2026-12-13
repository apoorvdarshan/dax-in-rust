# dax-in-rust

Dax's ([@thdxr](https://x.com/thdxr)) watercolour profile picture, painted from
nothing but Rust code.

![dax.png](dax.png)

No image files, no crates: `[dependencies]` is empty. Everything is generated
by the program:

- **Paper**: a cold-press sheet built from elongated cellular grains, lit by a
  low light from the upper left (`src/paper.rs`).
- **Paint**: transparent glazes that multiply the light coming back from the
  paper (Beer-Lambert in linear light). Each wash has wobbly edges, a dark rim
  where pigment dried, uneven flow, granulation in the paper's valleys and
  optional dry-brush skips (`src/paint.rs`).
- **Portrait**: the head, beard, shirt and line work, traced by eye from the
  original 200 x 200 picture onto a 200-unit canvas (`src/portrait.rs`).
- **PNG**: a from-scratch encoder with adaptive filters and DEFLATE (LZ77 +
  dynamic Huffman), CRC-32 and Adler-32 (`src/png.rs`).

## Run

```sh
cargo run --release                         # writes dax.png (1000 x 1000)
cargo run --release -- --size 400 --out pfp.png
```

Output is deterministic: the same size always gives the same picture.

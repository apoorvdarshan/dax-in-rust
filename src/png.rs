//! A minimal PNG writer: adaptive row filters + DEFLATE (LZ77 with dynamic
//! Huffman codes), CRC-32 and Adler-32, all from scratch.

pub fn encode(w: u32, h: u32, rgb: &[u8]) -> Vec<u8> {
    let stride = w as usize * 3;
    assert_eq!(rgb.len(), stride * h as usize);
    let mut raw = Vec::with_capacity((stride + 1) * h as usize);
    let mut prev = vec![0u8; stride];
    let mut cand = vec![vec![0u8; stride]; 5];
    for row in rgb.chunks(stride) {
        let mut best = (u64::MAX, 0);
        for (kind, out) in cand.iter_mut().enumerate() {
            filter(kind, row, &prev, out);
            let cost: u64 = out.iter().map(|&b| (b as i8).unsigned_abs() as u64).sum();
            if cost < best.0 {
                best = (cost, kind);
            }
        }
        raw.push(best.1 as u8);
        raw.extend_from_slice(&cand[best.1]);
        prev.copy_from_slice(row);
    }

    let mut zlib = vec![0x78, 0x9C];
    zlib.extend(deflate(&raw));
    zlib.extend(adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]); // 8-bit, RGB, deflate, adaptive filters, no interlace

    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}

fn filter(kind: usize, row: &[u8], prev: &[u8], out: &mut [u8]) {
    const BPP: usize = 3;
    for i in 0..row.len() {
        let a = if i >= BPP { row[i - BPP] } else { 0 };
        let b = prev[i];
        let c = if i >= BPP { prev[i - BPP] } else { 0 };
        let pred = match kind {
            0 => 0,
            1 => a,
            2 => b,
            3 => ((a as u16 + b as u16) / 2) as u8,
            _ => paeth(a, b, c),
        };
        out[i] = row[i].wrapping_sub(pred);
    }
}

fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *t = c;
    }
    !data.iter().fold(!0u32, |crc, &b| table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8))
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for block in data.chunks(5552) {
        for &x in block {
            a += x as u32;
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

// ---------------------------------------------------------------- DEFLATE

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097,
    6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
/// Order in which code-length code lengths are stored.
const CL_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

#[derive(Clone, Copy)]
enum Tok {
    Lit(u8),
    Copy { len: u16, dist: u16 },
}

fn len_code(len: u16) -> usize {
    LEN_BASE.partition_point(|&b| b <= len) - 1
}

fn dist_code(dist: u16) -> usize {
    DIST_BASE.partition_point(|&b| b <= dist) - 1
}

/// Greedy LZ77 with hash chains over a 32 KiB window.
fn lz77(data: &[u8]) -> Vec<Tok> {
    const WIN: usize = 32768;
    const HBITS: u32 = 15;
    const MAX_CHAIN: usize = 32;
    const MIN_LEN: usize = 4;
    const NONE: usize = usize::MAX;
    let hash = |i: usize| -> usize {
        let v = (data[i] as u32) << 16 | (data[i + 1] as u32) << 8 | data[i + 2] as u32;
        (v.wrapping_mul(0x9E37_79B1) >> (32 - HBITS)) as usize
    };
    let mut head = vec![NONE; 1 << HBITS];
    let mut prev = vec![NONE; WIN];
    let mut toks = Vec::with_capacity(data.len() / 2);
    let mut i = 0;
    while i < data.len() {
        let (mut best_len, mut best_dist) = (0, 0);
        if i + MIN_LEN <= data.len() {
            let max_len = (data.len() - i).min(258);
            let mut cand = head[hash(i)];
            let mut chain = 0;
            while cand != NONE && i - cand < WIN && chain < MAX_CHAIN {
                let mut l = 0;
                while l < max_len && data[cand + l] == data[i + l] {
                    l += 1;
                }
                if l > best_len {
                    best_len = l;
                    best_dist = i - cand;
                    if l == max_len {
                        break;
                    }
                }
                let next = prev[cand % WIN];
                if next == NONE || next >= cand {
                    break;
                }
                cand = next;
                chain += 1;
            }
        }
        let step = if best_len >= MIN_LEN {
            toks.push(Tok::Copy { len: best_len as u16, dist: best_dist as u16 });
            best_len
        } else {
            toks.push(Tok::Lit(data[i]));
            1
        };
        for k in i..i + step {
            if k + 3 <= data.len() {
                let h = hash(k);
                prev[k % WIN] = head[h];
                head[h] = k;
            }
        }
        i += step;
    }
    toks
}

struct Bits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl Bits {
    fn put(&mut self, v: u32, len: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += len;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Huffman codes go out most-significant bit first.
    fn code(&mut self, code: u16, len: u8) {
        let rev = (code as u32).reverse_bits() >> (32 - len as u32);
        self.put(rev, len as u32);
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

fn deflate(data: &[u8]) -> Vec<u8> {
    let toks = lz77(data);
    let mut bits = Bits { out: Vec::with_capacity(data.len()), acc: 0, n: 0 };
    if toks.is_empty() {
        bits.put(1, 1); // final block
        bits.put(1, 2); // fixed Huffman
        bits.put(0, 7); // end of block
        return bits.finish();
    }
    let blocks: Vec<&[Tok]> = toks.chunks(1 << 16).collect();
    for (i, block) in blocks.iter().enumerate() {
        write_block(&mut bits, block, i + 1 == blocks.len());
    }
    bits.finish()
}

fn write_block(bits: &mut Bits, toks: &[Tok], last: bool) {
    let mut lit_freq = [0u32; 286];
    let mut dist_freq = [0u32; 30];
    for t in toks {
        match *t {
            Tok::Lit(b) => lit_freq[b as usize] += 1,
            Tok::Copy { len, dist } => {
                lit_freq[257 + len_code(len)] += 1;
                dist_freq[dist_code(dist)] += 1;
            }
        }
    }
    lit_freq[256] = 1;
    let lit_len = huffman_lengths(&lit_freq, 15);
    let dist_len = huffman_lengths(&dist_freq, 15);
    let nlit = lit_len.iter().rposition(|&l| l != 0).map_or(257, |i| (i + 1).max(257));
    let ndist = dist_len.iter().rposition(|&l| l != 0).map_or(1, |i| i + 1);

    let mut lens = lit_len[..nlit].to_vec();
    lens.extend_from_slice(&dist_len[..ndist]);
    let rle = run_lengths(&lens);
    let mut cl_freq = [0u32; 19];
    for &(sym, _, _) in &rle {
        cl_freq[sym as usize] += 1;
    }
    let cl_len = huffman_lengths(&cl_freq, 7);
    let ncl = CL_ORDER.iter().rposition(|&s| cl_len[s] != 0).map_or(4, |i| (i + 1).max(4));

    bits.put(last as u32, 1);
    bits.put(2, 2); // dynamic Huffman
    bits.put((nlit - 257) as u32, 5);
    bits.put((ndist - 1) as u32, 5);
    bits.put((ncl - 4) as u32, 4);
    for &s in &CL_ORDER[..ncl] {
        bits.put(cl_len[s] as u32, 3);
    }
    let cl_code = canonical(&cl_len);
    for &(sym, extra, extra_bits) in &rle {
        bits.code(cl_code[sym as usize], cl_len[sym as usize]);
        if extra_bits > 0 {
            bits.put(extra as u32, extra_bits as u32);
        }
    }

    let lit_code = canonical(&lit_len);
    let dist_code_tab = canonical(&dist_len);
    for t in toks {
        match *t {
            Tok::Lit(b) => bits.code(lit_code[b as usize], lit_len[b as usize]),
            Tok::Copy { len, dist } => {
                let lc = len_code(len);
                bits.code(lit_code[257 + lc], lit_len[257 + lc]);
                if LEN_EXTRA[lc] > 0 {
                    bits.put((len - LEN_BASE[lc]) as u32, LEN_EXTRA[lc] as u32);
                }
                let dc = dist_code(dist);
                bits.code(dist_code_tab[dc], dist_len[dc]);
                if DIST_EXTRA[dc] > 0 {
                    bits.put((dist - DIST_BASE[dc]) as u32, DIST_EXTRA[dc] as u32);
                }
            }
        }
    }
    bits.code(lit_code[256], lit_len[256]);
}

/// Run-length encodes code lengths with symbols 16 (repeat), 17 and 18 (zeros).
fn run_lengths(lens: &[u8]) -> Vec<(u8, u8, u8)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lens.len() {
        let l = lens[i];
        let mut run = 1;
        while i + run < lens.len() && lens[i + run] == l {
            run += 1;
        }
        if l == 0 && run >= 3 {
            let r = run.min(138);
            if r >= 11 {
                out.push((18, (r - 11) as u8, 7));
            } else {
                out.push((17, (r - 3) as u8, 3));
            }
            i += r;
        } else if l != 0 && run >= 4 {
            let r = (run - 1).min(6);
            out.push((l, 0, 0));
            out.push((16, (r - 3) as u8, 2));
            i += 1 + r;
        } else {
            out.push((l, 0, 0));
            i += 1;
        }
    }
    out
}

/// Huffman code lengths, limited to `limit` bits by flattening the
/// frequencies until the tree is shallow enough. Always yields a complete code.
fn huffman_lengths(freq: &[u32], limit: u8) -> Vec<u8> {
    let mut f: Vec<u64> = freq.iter().map(|&x| x as u64).collect();
    // Two symbols minimum, so every code is complete.
    for i in 0..f.len() {
        if f.iter().filter(|&&x| x > 0).count() >= 2 {
            break;
        }
        if f[i] == 0 {
            f[i] = 1;
        }
    }
    loop {
        let lens = huffman_build(&f);
        if lens.iter().all(|&l| l <= limit) {
            return lens;
        }
        for x in f.iter_mut().filter(|x| **x > 1) {
            *x = (*x + 1) / 2;
        }
    }
}

fn huffman_build(f: &[u64]) -> Vec<u8> {
    use std::cmp::Reverse;
    use std::collections::BinaryHeap;
    let n = f.len();
    let mut parent = vec![usize::MAX; 2 * n];
    let mut heap: BinaryHeap<Reverse<(u64, usize)>> =
        (0..n).filter(|&i| f[i] > 0).map(|i| Reverse((f[i], i))).collect();
    let mut next = n;
    while heap.len() > 1 {
        let Reverse((fa, a)) = heap.pop().unwrap();
        let Reverse((fb, b)) = heap.pop().unwrap();
        parent[a] = next;
        parent[b] = next;
        heap.push(Reverse((fa + fb, next)));
        next += 1;
    }
    (0..n)
        .map(|i| {
            if f[i] == 0 {
                return 0;
            }
            let (mut depth, mut k) = (0u32, i);
            while parent[k] != usize::MAX {
                k = parent[k];
                depth += 1;
            }
            depth.min(255) as u8
        })
        .collect()
}

fn canonical(lens: &[u8]) -> Vec<u16> {
    let mut count = [0u16; 16];
    for &l in lens.iter().filter(|&&l| l > 0) {
        count[l as usize] += 1;
    }
    let mut next = [0u16; 16];
    let mut code = 0u16;
    for bits in 1..16 {
        code = (code + count[bits - 1]) << 1;
        next[bits] = code;
    }
    lens.iter()
        .map(|&l| {
            if l == 0 {
                return 0;
            }
            let c = next[l as usize];
            next[l as usize] += 1;
            c
        })
        .collect()
}

//! Bit-exact, safe-Rust port of zlib's **level 1** compressor
//! (`deflate_fast` from `deflate.c` + the Huffman machinery of `trees.c`).
//!
//! GitHub encodes identicons with zlib level 1 (`windowBits=15`, `memLevel=8`,
//! default strategy, one `Z_FINISH` call). Reproducing its PNG files *byte for
//! byte* therefore requires the same LZ77 matcher (hash chains, `max_chain=4`,
//! `nice_length=8`, lazy-less) and the same block/Huffman decisions as zlib.
//! This module mirrors the C control flow on purpose; identifiers follow zlib.

// The port intentionally keeps zlib's names, loop shapes and integer widths so it can be
// audited line by line against `deflate.c` / `trees.c`; the casts below are all range-checked
// by construction (indices < 573, lengths <= 258, distances <= 32506).
#![allow(
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::needless_continue,
    clippy::match_same_arms,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss
)]

use std::sync::OnceLock;

const W_SIZE: usize = 1 << 15;
const W_MASK: usize = W_SIZE - 1;
const WINDOW_SIZE: usize = 2 * W_SIZE;
const HASH_BITS: usize = 15; // memLevel 8 + 7
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: usize = HASH_SIZE - 1;
const HASH_SHIFT: usize = (HASH_BITS + 2) / 3;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MIN_LOOKAHEAD: usize = MAX_MATCH + MIN_MATCH + 1;
const MAX_DIST: usize = W_SIZE - MIN_LOOKAHEAD;
const LIT_BUFSIZE: usize = 1 << 14; // memLevel 8 + 6
const SYM_END: usize = LIT_BUFSIZE - 1;

// configuration_table[1] = {4, 4, 8, 4, deflate_fast}
const MAX_INSERT_LENGTH: usize = 4;
const NICE_LENGTH: usize = 8;
const MAX_CHAIN_LENGTH: usize = 4;

const LENGTH_CODES: usize = 29;
const LITERALS: usize = 256;
const L_CODES: usize = LITERALS + 1 + LENGTH_CODES; // 286
const D_CODES: usize = 30;
const BL_CODES: usize = 19;
const HEAP_SIZE: usize = 2 * L_CODES + 1; // 573
const MAX_BITS: usize = 15;
const MAX_BL_BITS: usize = 7;
const END_BLOCK: usize = 256;
const REP_3_6: usize = 16;
const REPZ_3_10: usize = 17;
const REPZ_11_138: usize = 18;

const EXTRA_LBITS: [u8; LENGTH_CODES] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const EXTRA_DBITS: [u8; D_CODES] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const EXTRA_BLBITS: [u8; BL_CODES] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 3, 7];
const BL_ORDER: [usize; BL_CODES] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

// ───────────────────────────── static tables ─────────────────────────────

struct Tables {
    length_code: [u8; 256],
    dist_code: [u8; 512],
    base_length: [usize; LENGTH_CODES],
    base_dist: [usize; D_CODES],
    static_l_code: [u16; L_CODES + 2],
    static_l_len: [u16; L_CODES + 2],
    static_d_code: [u16; D_CODES],
    static_d_len: [u16; D_CODES],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(Tables::new)
}

impl Tables {
    #[allow(clippy::cast_possible_truncation)] // all values are < 256 by construction
    fn new() -> Self {
        let mut length_code = [0u8; 256];
        let mut base_length = [0usize; LENGTH_CODES];
        let mut length = 0usize;
        for code in 0..LENGTH_CODES - 1 {
            base_length[code] = length;
            for _ in 0..1usize << EXTRA_LBITS[code] {
                length_code[length] = code as u8;
                length += 1;
            }
        }
        length_code[length - 1] = (LENGTH_CODES - 1) as u8;

        let mut dist_code = [0u8; 512];
        let mut base_dist = [0usize; D_CODES];
        let mut dist = 0usize;
        for code in 0..16 {
            base_dist[code] = dist;
            for _ in 0..1usize << EXTRA_DBITS[code] {
                dist_code[dist] = code as u8;
                dist += 1;
            }
        }
        dist >>= 7;
        for code in 16..D_CODES {
            base_dist[code] = dist << 7;
            for _ in 0..1usize << (EXTRA_DBITS[code] - 7) {
                dist_code[256 + dist] = code as u8;
                dist += 1;
            }
        }

        let mut static_l_len = [0u16; L_CODES + 2];
        let mut bl_count = [0u16; MAX_BITS + 1];
        for (n, l) in static_l_len.iter_mut().enumerate() {
            *l = match n {
                0..=143 => 8,
                144..=255 => 9,
                256..=279 => 7,
                _ => 8,
            };
            bl_count[usize::from(*l)] += 1;
        }
        let mut static_l_code = [0u16; L_CODES + 2];
        gen_codes(&static_l_len, &mut static_l_code, L_CODES + 1, &bl_count);

        let mut static_d_code = [0u16; D_CODES];
        for (n, c) in static_d_code.iter_mut().enumerate() {
            *c = bi_reverse(n as u16, 5);
        }

        Self {
            length_code,
            dist_code,
            base_length,
            base_dist,
            static_l_code,
            static_l_len,
            static_d_code,
            static_d_len: [5; D_CODES],
        }
    }

    fn d_code(&self, dist: usize) -> usize {
        usize::from(if dist < 256 {
            self.dist_code[dist]
        } else {
            self.dist_code[256 + (dist >> 7)]
        })
    }
}

fn bi_reverse(mut code: u16, len: usize) -> u16 {
    let mut res = 0u16;
    for _ in 0..len {
        res = (res << 1) | (code & 1);
        code >>= 1;
    }
    res
}

#[allow(clippy::cast_possible_truncation)] // zlib uses 16-bit arithmetic here
fn gen_codes(len: &[u16], code: &mut [u16], max_code: usize, bl_count: &[u16; MAX_BITS + 1]) {
    let mut next = [0u16; MAX_BITS + 1];
    let mut c = 0u32;
    for bits in 1..=MAX_BITS {
        c = (c + u32::from(bl_count[bits - 1])) << 1;
        next[bits] = c as u16;
    }
    for n in 0..=max_code {
        let l = usize::from(len[n]);
        if l == 0 {
            continue;
        }
        code[n] = bi_reverse(next[l], l);
        next[l] = next[l].wrapping_add(1);
    }
}

// ───────────────────────────── bit writer ─────────────────────────────

struct Bits {
    out: Vec<u8>,
    buf: u64,
    n: u32,
}

impl Bits {
    #[allow(clippy::cast_possible_truncation)]
    fn send_bits(&mut self, value: usize, length: usize) {
        self.buf |= (value as u64) << self.n;
        self.n += length as u32;
        while self.n >= 8 {
            self.out.push(self.buf as u8);
            self.buf >>= 8;
            self.n -= 8;
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    fn windup(&mut self) {
        if self.n > 0 {
            self.out.push(self.buf as u8);
        }
        self.buf = 0;
        self.n = 0;
    }
}

// ───────────────────────────── Huffman trees ─────────────────────────────

struct Tree {
    freq: Vec<u32>,
    code: Vec<u16>,
    dad: Vec<u16>,
    len: Vec<u16>,
    max_code: usize,
}

impl Tree {
    fn new(size: usize) -> Self {
        Self {
            freq: vec![0; size],
            code: vec![0; size],
            dad: vec![0; size],
            len: vec![0; size],
            max_code: 0,
        }
    }
}

struct Desc<'a> {
    stree_len: Option<&'a [u16]>,
    extra: &'a [u8],
    base: usize,
    elems: usize,
    max_length: usize,
}

struct TreeState {
    heap: [usize; HEAP_SIZE + 1],
    heap_len: usize,
    heap_max: usize,
    depth: [u8; HEAP_SIZE],
    bl_count: [u16; MAX_BITS + 1],
    opt_len: i64,
    static_len: i64,
}

fn smaller(t: &Tree, n: usize, m: usize, depth: &[u8]) -> bool {
    t.freq[n] < t.freq[m] || (t.freq[n] == t.freq[m] && depth[n] <= depth[m])
}

fn pqdownheap(t: &Tree, st: &mut TreeState, mut k: usize) {
    let v = st.heap[k];
    let mut j = k << 1;
    while j <= st.heap_len {
        if j < st.heap_len && smaller(t, st.heap[j + 1], st.heap[j], &st.depth) {
            j += 1;
        }
        if smaller(t, v, st.heap[j], &st.depth) {
            break;
        }
        st.heap[k] = st.heap[j];
        k = j;
        j <<= 1;
    }
    st.heap[k] = v;
}

#[allow(clippy::cast_possible_truncation)] // node indices < 573
fn gen_bitlen(t: &mut Tree, d: &Desc<'_>, st: &mut TreeState) {
    let max_code = t.max_code;
    let max_length = d.max_length;
    let mut overflow = 0i32;

    st.bl_count = [0; MAX_BITS + 1];
    t.len[st.heap[st.heap_max]] = 0; // root of the heap

    for h in st.heap_max + 1..HEAP_SIZE {
        let n = st.heap[h];
        let mut bits = usize::from(t.len[usize::from(t.dad[n])]) + 1;
        if bits > max_length {
            bits = max_length;
            overflow += 1;
        }
        t.len[n] = bits as u16;
        if n > max_code {
            continue; // not a leaf
        }
        st.bl_count[bits] += 1;
        let xbits = if n >= d.base {
            usize::from(d.extra[n - d.base])
        } else {
            0
        };
        let f = i64::from(t.freq[n]);
        st.opt_len += f * (bits + xbits) as i64;
        if let Some(sl) = d.stree_len {
            st.static_len += f * (i64::from(sl[n]) + xbits as i64);
        }
    }
    if overflow == 0 {
        return;
    }
    loop {
        let mut bits = max_length - 1;
        while st.bl_count[bits] == 0 {
            bits -= 1;
        }
        st.bl_count[bits] -= 1;
        st.bl_count[bits + 1] += 2;
        st.bl_count[max_length] -= 1;
        overflow -= 2;
        if overflow <= 0 {
            break;
        }
    }
    let mut h = HEAP_SIZE;
    for bits in (1..=max_length).rev() {
        let mut n = st.bl_count[bits];
        while n != 0 {
            h -= 1;
            let m = st.heap[h];
            if m > max_code {
                continue;
            }
            if usize::from(t.len[m]) != bits {
                st.opt_len += (bits as i64 - i64::from(t.len[m])) * i64::from(t.freq[m]);
                t.len[m] = bits as u16;
            }
            n -= 1;
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn build_tree(t: &mut Tree, d: &Desc<'_>, st: &mut TreeState) {
    let elems = d.elems;
    let mut max_code: isize = -1;
    st.heap_len = 0;
    st.heap_max = HEAP_SIZE;

    for n in 0..elems {
        if t.freq[n] != 0 {
            st.heap_len += 1;
            st.heap[st.heap_len] = n;
            max_code = n as isize;
            st.depth[n] = 0;
        } else {
            t.len[n] = 0;
        }
    }
    // Force at least two codes of non-zero frequency.
    while st.heap_len < 2 {
        let node = if max_code < 2 {
            max_code += 1;
            max_code as usize
        } else {
            0
        };
        st.heap_len += 1;
        st.heap[st.heap_len] = node;
        t.freq[node] = 1;
        st.depth[node] = 0;
        st.opt_len -= 1;
        if let Some(sl) = d.stree_len {
            st.static_len -= i64::from(sl[node]);
        }
    }
    t.max_code = max_code as usize;

    for n in (1..=st.heap_len / 2).rev() {
        pqdownheap(t, st, n);
    }

    let mut node = elems;
    loop {
        let n = st.heap[1];
        st.heap[1] = st.heap[st.heap_len];
        st.heap_len -= 1;
        pqdownheap(t, st, 1);
        let m = st.heap[1];

        st.heap_max -= 1;
        st.heap[st.heap_max] = n;
        st.heap_max -= 1;
        st.heap[st.heap_max] = m;

        t.freq[node] = t.freq[n] + t.freq[m];
        st.depth[node] = st.depth[n].max(st.depth[m]) + 1;
        t.dad[n] = node as u16;
        t.dad[m] = node as u16;
        st.heap[1] = node;
        node += 1;
        pqdownheap(t, st, 1);
        if st.heap_len < 2 {
            break;
        }
    }
    st.heap_max -= 1;
    st.heap[st.heap_max] = st.heap[1];

    gen_bitlen(t, d, st);
    let max_code = t.max_code;
    gen_codes(&t.len, &mut t.code, max_code, &st.bl_count);
}

fn scan_tree(t: &mut Tree, max_code: usize, bl: &mut Tree) {
    let mut prevlen: i32 = -1;
    let mut nextlen = i32::from(t.len[0]);
    let mut count = 0;
    let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };
    t.len[max_code + 1] = 0xffff; // guard

    for n in 0..=max_code {
        let curlen = nextlen;
        nextlen = i32::from(t.len[n + 1]);
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            bl.freq[curlen as usize] += count as u32;
        } else if curlen != 0 {
            if curlen != prevlen {
                bl.freq[curlen as usize] += 1;
            }
            bl.freq[REP_3_6] += 1;
        } else if count <= 10 {
            bl.freq[REPZ_3_10] += 1;
        } else {
            bl.freq[REPZ_11_138] += 1;
        }
        count = 0;
        prevlen = curlen;
        (max_count, min_count) = if nextlen == 0 {
            (138, 3)
        } else if curlen == nextlen {
            (6, 3)
        } else {
            (7, 4)
        };
    }
}

fn send_tree(bits: &mut Bits, t: &Tree, max_code: usize, bl: &Tree) {
    let send =
        |bits: &mut Bits, c: usize| bits.send_bits(usize::from(bl.code[c]), usize::from(bl.len[c]));
    let mut prevlen: i32 = -1;
    let mut nextlen = i32::from(t.len[0]);
    let mut count = 0;
    let (mut max_count, mut min_count) = if nextlen == 0 { (138, 3) } else { (7, 4) };

    for n in 0..=max_code {
        let curlen = nextlen;
        nextlen = i32::from(t.len[n + 1]);
        count += 1;
        if count < max_count && curlen == nextlen {
            continue;
        } else if count < min_count {
            for _ in 0..count {
                send(bits, curlen as usize);
            }
        } else if curlen != 0 {
            if curlen != prevlen {
                send(bits, curlen as usize);
                count -= 1;
            }
            send(bits, REP_3_6);
            bits.send_bits(count as usize - 3, 2);
        } else if count <= 10 {
            send(bits, REPZ_3_10);
            bits.send_bits(count as usize - 3, 3);
        } else {
            send(bits, REPZ_11_138);
            bits.send_bits(count as usize - 11, 7);
        }
        count = 0;
        prevlen = curlen;
        (max_count, min_count) = if nextlen == 0 {
            (138, 3)
        } else if curlen == nextlen {
            (6, 3)
        } else {
            (7, 4)
        };
    }
}

// ───────────────────────────── deflate_fast ─────────────────────────────

struct Deflater<'a> {
    input: &'a [u8],
    next_in: usize,
    window: Vec<u8>,
    prev: Vec<u16>,
    head: Vec<u16>,
    ins_h: usize,
    strstart: usize,
    lookahead: usize,
    block_start: i64,
    match_start: usize,
    match_length: usize,

    syms: Vec<(u16, u8)>, // (distance, lit | len-3); distance 0 = literal
    ltree: Tree,
    dtree: Tree,
    bltree: Tree,
    st: TreeState,
    bits: Bits,
}

impl<'a> Deflater<'a> {
    fn new(input: &'a [u8]) -> Self {
        let mut d = Self {
            input,
            next_in: 0,
            window: vec![0; WINDOW_SIZE],
            prev: vec![0; W_SIZE],
            head: vec![0; HASH_SIZE],
            ins_h: 0,
            strstart: 0,
            lookahead: 0,
            block_start: 0,
            match_start: 0,
            match_length: MIN_MATCH - 1,
            syms: Vec::with_capacity(SYM_END),
            ltree: Tree::new(HEAP_SIZE),
            dtree: Tree::new(2 * D_CODES + 1),
            bltree: Tree::new(2 * BL_CODES + 1),
            st: TreeState {
                heap: [0; HEAP_SIZE + 1],
                heap_len: 0,
                heap_max: 0,
                depth: [0; HEAP_SIZE],
                bl_count: [0; MAX_BITS + 1],
                opt_len: 0,
                static_len: 0,
            },
            bits: Bits {
                out: Vec::with_capacity(8192),
                buf: 0,
                n: 0,
            },
        };
        d.init_block();
        d
    }

    fn init_block(&mut self) {
        self.ltree.freq[..L_CODES].fill(0);
        self.dtree.freq[..D_CODES].fill(0);
        self.bltree.freq[..BL_CODES].fill(0);
        self.ltree.freq[END_BLOCK] = 1;
        self.st.opt_len = 0;
        self.st.static_len = 0;
        self.syms.clear();
    }

    fn update_hash(h: usize, c: u8) -> usize {
        ((h << HASH_SHIFT) ^ usize::from(c)) & HASH_MASK
    }

    #[allow(clippy::cast_possible_truncation)] // positions < 65536
    fn insert_string(&mut self, s: usize) -> usize {
        self.ins_h = Self::update_hash(self.ins_h, self.window[s + MIN_MATCH - 1]);
        let h = self.head[self.ins_h];
        self.prev[s & W_MASK] = h;
        self.head[self.ins_h] = s as u16;
        usize::from(h)
    }

    fn slide_hash(&mut self) {
        let w = W_SIZE as u16;
        for m in self.head.iter_mut().chain(self.prev.iter_mut()) {
            *m = if *m >= w { *m - w } else { 0 };
        }
    }

    fn fill_window(&mut self) {
        loop {
            let mut more = WINDOW_SIZE - self.lookahead - self.strstart;
            if self.strstart >= W_SIZE + MAX_DIST {
                let valid = W_SIZE - more;
                self.window.copy_within(W_SIZE..W_SIZE + valid, 0);
                self.match_start = self.match_start.wrapping_sub(W_SIZE);
                self.strstart -= W_SIZE;
                self.block_start -= W_SIZE as i64;
                self.slide_hash();
                more += W_SIZE;
            }
            let avail = self.input.len() - self.next_in;
            if avail == 0 {
                break;
            }
            let n = avail.min(more);
            let dst = self.strstart + self.lookahead;
            self.window[dst..dst + n].copy_from_slice(&self.input[self.next_in..self.next_in + n]);
            self.next_in += n;
            self.lookahead += n;

            if self.lookahead >= MIN_MATCH {
                let s = self.strstart;
                self.ins_h = Self::update_hash(usize::from(self.window[s]), self.window[s + 1]);
            }
            if !(self.lookahead < MIN_LOOKAHEAD && self.next_in < self.input.len()) {
                break;
            }
        }
    }

    fn longest_match(&mut self, mut cur_match: usize) -> usize {
        let w = &self.window;
        let s = self.strstart;
        let mut chain_length = MAX_CHAIN_LENGTH;
        let mut best_len = MIN_MATCH - 1; // prev_length is constant in deflate_fast
        let nice_match = NICE_LENGTH.min(self.lookahead);
        let limit = s.saturating_sub(MAX_DIST);

        loop {
            let m = cur_match;
            if w[m + best_len] == w[s + best_len]
                && w[m + best_len - 1] == w[s + best_len - 1]
                && w[m] == w[s]
                && w[m + 1] == w[s + 1]
            {
                // zlib skips index 2: equal hash + equal bytes 0,1 imply equal byte 2.
                let mut len = MIN_MATCH;
                while len < MAX_MATCH && w[s + len] == w[m + len] {
                    len += 1;
                }
                if len > best_len {
                    self.match_start = cur_match;
                    best_len = len;
                    if len >= nice_match {
                        break;
                    }
                }
            }
            cur_match = usize::from(self.prev[cur_match & W_MASK]);
            if cur_match <= limit {
                break;
            }
            chain_length -= 1;
            if chain_length == 0 {
                break;
            }
        }
        best_len.min(self.lookahead)
    }

    fn tally_lit(&mut self, c: u8) -> bool {
        self.syms.push((0, c));
        self.ltree.freq[usize::from(c)] += 1;
        self.syms.len() == SYM_END
    }

    #[allow(clippy::cast_possible_truncation)] // dist <= 32506, len <= 255
    fn tally_dist(&mut self, dist: usize, len: usize) -> bool {
        let t = tables();
        self.syms.push((dist as u16, len as u8));
        self.ltree.freq[usize::from(t.length_code[len]) + LITERALS + 1] += 1;
        self.dtree.freq[t.d_code(dist - 1)] += 1;
        self.syms.len() == SYM_END
    }

    fn run(&mut self) {
        loop {
            if self.lookahead < MIN_LOOKAHEAD {
                self.fill_window();
                if self.lookahead == 0 {
                    break;
                }
            }
            let mut hash_head = 0;
            if self.lookahead >= MIN_MATCH {
                hash_head = self.insert_string(self.strstart);
            }
            if hash_head != 0 && self.strstart - hash_head <= MAX_DIST {
                self.match_length = self.longest_match(hash_head);
            }
            let bflush;
            if self.match_length >= MIN_MATCH {
                bflush = self.tally_dist(
                    self.strstart - self.match_start,
                    self.match_length - MIN_MATCH,
                );
                self.lookahead -= self.match_length;
                if self.match_length <= MAX_INSERT_LENGTH && self.lookahead >= MIN_MATCH {
                    self.match_length -= 1;
                    loop {
                        self.strstart += 1;
                        self.insert_string(self.strstart);
                        self.match_length -= 1;
                        if self.match_length == 0 {
                            break;
                        }
                    }
                    self.strstart += 1;
                } else {
                    self.strstart += self.match_length;
                    self.match_length = 0;
                    let s = self.strstart;
                    self.ins_h = Self::update_hash(usize::from(self.window[s]), self.window[s + 1]);
                }
            } else {
                bflush = self.tally_lit(self.window[self.strstart]);
                self.lookahead -= 1;
                self.strstart += 1;
            }
            if bflush {
                self.flush_block(false);
            }
        }
        self.flush_block(true);
    }

    // ── _tr_flush_block ──
    #[allow(
        clippy::cast_possible_wrap,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    fn flush_block(&mut self, last: bool) {
        let t = tables();
        let stored_len = (self.strstart as i64 - self.block_start) as usize;

        let l_desc = Desc {
            stree_len: Some(&t.static_l_len),
            extra: &EXTRA_LBITS,
            base: LITERALS + 1,
            elems: L_CODES,
            max_length: MAX_BITS,
        };
        let d_desc = Desc {
            stree_len: Some(&t.static_d_len),
            extra: &EXTRA_DBITS,
            base: 0,
            elems: D_CODES,
            max_length: MAX_BITS,
        };
        let bl_desc = Desc {
            stree_len: None,
            extra: &EXTRA_BLBITS,
            base: 0,
            elems: BL_CODES,
            max_length: MAX_BL_BITS,
        };

        build_tree(&mut self.ltree, &l_desc, &mut self.st);
        build_tree(&mut self.dtree, &d_desc, &mut self.st);

        // build_bl_tree
        let (lmax, dmax) = (self.ltree.max_code, self.dtree.max_code);
        scan_tree(&mut self.ltree, lmax, &mut self.bltree);
        scan_tree(&mut self.dtree, dmax, &mut self.bltree);
        build_tree(&mut self.bltree, &bl_desc, &mut self.st);
        let mut max_blindex = BL_CODES - 1;
        while max_blindex >= 3 && self.bltree.len[BL_ORDER[max_blindex]] == 0 {
            max_blindex -= 1;
        }
        self.st.opt_len += 3 * (max_blindex as i64 + 1) + 5 + 5 + 4;

        let opt_lenb = (self.st.opt_len + 3 + 7) >> 3;
        let static_lenb = (self.st.static_len + 3 + 7) >> 3;
        let opt_lenb = if static_lenb <= opt_lenb {
            static_lenb
        } else {
            opt_lenb
        };
        let last_bit = usize::from(last);

        if stored_len as i64 + 4 <= opt_lenb && self.block_start >= 0 {
            // _tr_stored_block
            self.bits.send_bits(last_bit, 3);
            self.bits.windup();
            let len = stored_len as u16;
            self.bits.out.extend_from_slice(&len.to_le_bytes());
            self.bits.out.extend_from_slice(&(!len).to_le_bytes());
            let start = self.block_start as usize;
            self.bits
                .out
                .extend_from_slice(&self.window[start..start + stored_len]);
        } else if static_lenb == opt_lenb {
            self.bits.send_bits((1 << 1) + last_bit, 3);
            compress_block(
                &mut self.bits,
                &self.syms,
                (&t.static_l_code, &t.static_l_len),
                (&t.static_d_code, &t.static_d_len),
                t,
            );
        } else {
            self.bits.send_bits((2 << 1) + last_bit, 3);
            // send_all_trees
            let (lcodes, dcodes, blcodes) = (lmax + 1, dmax + 1, max_blindex + 1);
            self.bits.send_bits(lcodes - 257, 5);
            self.bits.send_bits(dcodes - 1, 5);
            self.bits.send_bits(blcodes - 4, 4);
            for &o in &BL_ORDER[..blcodes] {
                self.bits.send_bits(usize::from(self.bltree.len[o]), 3);
            }
            send_tree(&mut self.bits, &self.ltree, lcodes - 1, &self.bltree);
            send_tree(&mut self.bits, &self.dtree, dcodes - 1, &self.bltree);
            compress_block(
                &mut self.bits,
                &self.syms,
                (&self.ltree.code, &self.ltree.len),
                (&self.dtree.code, &self.dtree.len),
                t,
            );
        }
        self.init_block();
        if last {
            self.bits.windup();
        }
        self.block_start = self.strstart as i64;
    }
}

type CodeLen<'a> = (&'a [u16], &'a [u16]);

fn compress_block(bits: &mut Bits, syms: &[(u16, u8)], l: CodeLen<'_>, d: CodeLen<'_>, t: &Tables) {
    let send = |bits: &mut Bits, (code, len): CodeLen<'_>, c: usize| {
        bits.send_bits(usize::from(code[c]), usize::from(len[c]));
    };
    for &(dist, lc) in syms {
        if dist == 0 {
            send(bits, l, usize::from(lc));
        } else {
            let mut lc = usize::from(lc);
            let code = usize::from(t.length_code[lc]);
            send(bits, l, code + LITERALS + 1);
            let extra = usize::from(EXTRA_LBITS[code]);
            if extra != 0 {
                lc -= t.base_length[code];
                bits.send_bits(lc, extra);
            }
            let dist = usize::from(dist) - 1;
            let code = t.d_code(dist);
            send(bits, d, code);
            let extra = usize::from(EXTRA_DBITS[code]);
            if extra != 0 {
                bits.send_bits(dist - t.base_dist[code], extra);
            }
        }
    }
    send(bits, l, END_BLOCK);
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= 65521;
        b %= 65521;
    }
    (b << 16) | a
}

/// zlib-wrapped stream, byte-identical to `zlib.compress(data, 1)` of zlib 1.2.x/1.3.x
/// (`windowBits=15`, `memLevel=8`).
#[must_use]
pub fn zlib_compress_level1(data: &[u8]) -> Vec<u8> {
    let mut d = Deflater::new(data);
    d.run();
    let mut out = Vec::with_capacity(d.bits.out.len() + 6);
    out.extend_from_slice(&[0x78, 0x01]);
    out.extend_from_slice(&d.bits.out);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

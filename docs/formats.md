# Identicons V1 format

To reproduce an avatar, hash the namespace and seed, derive the grid and
foreground from that digest, then render the grid. Only the first step
determines the identity. Changing the palette or image size leaves the
grid unchanged.

All hashes use [SHA3-512](https://doi.org/10.6028/NIST.FIPS.202).
Byte values in the tables are hexadecimal. All indices start at zero.

## Identity digest

Concatenate the fields in order and hash the resulting bytes once.

| Field | Bytes |
| --- | --- |
| Magic | ASCII `identicons` followed by `00` |
| Framing version | `01` |
| Hash algorithm | `01` |
| Identity domain | `01` |
| Namespace length | Unsigned 64-bit big-endian byte count |
| Namespace | Exactly the declared number of bytes |
| Seed length | Unsigned 64-bit big-endian byte count |
| Seed | Exactly the declared number of bytes |

The default namespace is empty. An empty field still has an eight-byte
length prefix. For example, the complete input for the seed `alice` in
the default namespace is 35 bytes long.

```text
69 64 65 6e 74 69 63 6f 6e 73 00 01 01 01
00 00 00 00 00 00 00 00
00 00 00 00 00 00 00 05
61 6c 69 63 65
```

The lengths uniquely determine the field boundaries. There is no case
folding, Unicode normalisation or other transformation of the bytes.
If a seed contains multiple application fields, the caller must encode
their boundaries.

Encode a numeric `u64` ID as decimal ASCII without leading zeros. Zero
is the single byte `30`. The number 42 and the bytes `34 32` therefore
give the same digest in the same namespace.

The digest is 64 bytes. Its canonical text form is 128 lowercase hex
digits in byte order. The Rust parser accepts either case and rejects
prefixes, whitespace and separators. Neither form includes the format
identifier. Store `identicons-identity-v1-sha3-512` separately when
multiple formats share storage. Parsing cannot verify the digest's origin.

## Visual blocks

Hash the following 81 bytes for each block. Use the raw identity digest
as the final field. Hashing its hex representation produces a different
result.

| Byte offsets | Field | Bytes |
| --- | --- | --- |
| 0 to 12 | Common prefix | ASCII `identicons` followed by `00 01 01` |
| 13 | Domain | `02` for the pattern, `03` for the colour |
| 14 | Profile | `01` for `AvatarV1`, `02` for `DenseV1`, `03` for `BlocksV1`, `04` for `ClassicV1` |
| 15 | Symmetry | `01` for horizontal, `02` for vertical, `03` for none |
| 16 | Counter | `00` for the first block, `01` for the second |
| 17 to 80 | Identity | 64 digest bytes |

### Pattern

Start with pattern block zero. Read bytes in order, least significant
bit first within each byte. Discard unused bits after the last row.

| Profile | Grid | Bits with either reflection | Bits without reflection |
| --- | --- | ---: | ---: |
| `AvatarV1` | 15 × 15 | 120 | 225 |
| `DenseV1` | 27 × 27 | 378 | 729 |
| `BlocksV1` | 25 × 25 | 125 | 225 |
| `ClassicV1` | 5 × 5 | 15 | 25 |

#### AvatarV1, DenseV1 and ClassicV1

A set bit fills a cell. Visit the independent
rectangle from left to right, then top to bottom, without padding rows.

| Symmetry | Independent rectangle | How to complete the grid |
| --- | --- | --- |
| Horizontal | Left half including the centre column | Reflect left to right |
| Vertical | Top half including the centre row | Reflect top to bottom |
| None | Entire grid | No reflection |

Each centre line appears once. For example, horizontal `AvatarV1` reads
eight bits per row for 15 rows. The eighth bit is the centre cell of
each row. The first seven bits appear again in reverse order.

Only `DenseV1` without reflection needs a second block. Read all 512 bits
of block zero followed by the first 217 bits of block one. Ignore unused
bits. If the entire grid is empty, fill the centre cell. Leave every
other pattern unchanged.

#### BlocksV1

Divide the grid into five rows of five tiles. Each tile covers 5 × 5
cells. The majority colour sets its silhouette. Two exceptions in each
independently encoded region distinguish otherwise identical silhouettes.

For either reflection, encode the left 13 columns first. Each tile row
has widths 5, 5 and 3, including the centre column once. Without
reflection, encode all five tiles at width 5. Visit tiles left to right
and then top to bottom. There is no padding between tiles or rows.

1. Read one base bit, where one means foreground.
2. Read an unsigned integer `code` least significant bit first. Use eight
   bits at width 5 or six bits at width 3.
3. Number the `m = 5 * width` cells in the region from zero in row-major
   order. Set `a = code mod m` and `b = (a + 1 + floor(code / m)) mod m`.
4. Fill the region with the base bit and invert cells `a` and `b`.

For horizontal reflection, copy columns 0 through 11 into columns 24
through 13 in that order. For vertical reflection, do the same and then
transpose the complete grid. Without reflection, use the grid as drawn.

The majority recovers the base bit. The forward distance from `a` to
`b` is at most 11 of 25 cells or 5 of 15, strictly less than half a
cycle. The shorter direction therefore identifies `a` and the distance
recovers the quotient. Every code has a distinct result and every region
contains both colours. No blank handling is needed. The five tile rows
consume `5 * (9 + 9 + 7) = 125` bits with reflection or `25 * 9 = 225`
bits without it.

#### Row representation

In the Rust API, `Pattern::rows` returns one `u32` per row, with the
leftmost cell in bit zero. The ASCII representation uses `#` for filled
cells and `.` for empty cells, with a newline after every row.

### Foreground and background

For an ordered palette of `C` foregrounds, select entry
`colour_block[0] & (C - 1)` using colour block zero. A single foreground
always has index zero, so implementations may skip that hash.

Use the ordered RGB8 values in the [V1 vectors](../tests/conformance-v1.json)
or the [Rust tables](../src/palette.rs). Both built-in palettes have 64
foregrounds. The light background is `#f0f0f0` and the dark background
is `#181818`. The default configuration uses `AvatarV1`, horizontal
symmetry and the light palette.

Custom palettes contain 1, 2, 4, 8, 16, 32 or 64 distinct foregrounds.
All colours are opaque sRGB. Each foreground must have at least 3:1
contrast against the background under the following integer calculation.

1. For each channel byte, set `u = byte / 255` using real division.
   If `u <= 0.04045`, use `v = u / 12.92`. Otherwise use
   `v = ((u + 0.055) / 1.055)^2.4`.
2. Set each linear channel to `floor(v * 1000000 + 0.5)`. The Rust
   implementation uses the precomputed `LINEAR_SRGB` table.
3. Compute `L = 2126 * R + 7152 * G + 722 * B + 500000000` for each
   colour using at least 64-bit arithmetic. Accept the pair when
   `max(Lfg, Lbg) >= 3 * min(Lfg, Lbg)`.

## Pixel layout

Let `E` be the square image edge in pixels, `G` the grid width in cells
and `M` the minimum margin in pixels. Require `G <= E <= 8192` and
`0 <= 2 * M <= E - G`. The default edge is 420 and the default minimum
margin is 30. For an automatically scaled margin, `Layout::for_profile`
uses `min(floor(E / 14), floor((E - G) / 2))`.

```text
pitch  = floor((E - 2 * M) / G)
origin = floor((E - G * pitch) / 2)
x      = origin + column * pitch
y      = origin + row * pitch
```

Start with the background. For each filled cell, paint a square of
`pitch` pixels per side with its top left pixel at `(x, y)`. Any odd
pixel left over goes to the bottom and right margins.

### Thumbnail layout

`Layout::for_thumbnail` and the CLI's `--thumbnail` option use a
narrow border and round each grid boundary independently. The default
layout, proportional layout and explicit margins still follow the
uniform square rule above.

```text
M = min(floor((E + 16) / 32), floor((E - G) / 2))
S = E - 2 * M
boundary(i) = M + floor((i * S + floor(G / 2)) / G)
```

Use the half-open interval from `boundary(i)` to `boundary(i + 1)`
on each axis. Both grids have odd widths, so rounding has no half-pixel
ties. Opposite cells have equal widths, all cells remain visible and
the widest and narrowest cells differ by at most one pixel. At 24 pixels
the avatar grid spans 22 pixels with one- and two-pixel cells. At 32,
64, 128 and 256 pixels the cells are square and the borders measure
1, 2, 4 and 8 pixels respectively.

### Pixel and vector formats

RGB8 output stores red, green and blue bytes for each pixel, in row-major
order from the top left. RGBA8 appends an alpha byte of 255 to each
pixel. Strided output preserves the same active pixels and leaves
padding and trailing bytes untouched. Packed indexed buffers and one-bit indexed PNG use index 0 for background
and 1 for foreground. PNG packs the leftmost pixel into the most significant
bit of each scanline's first byte. Each row is byte-aligned; unused low
bits at the end of a packed row are zero. Both PNG modes decode to the same RGB8
pixels. PNG output declares the sRGB source color space. Encoder versions and compression settings can change file bytes.

SVG uses the same edge and cell coordinates. The renderer draws a solid
background and groups adjacent filled cells in each row into horizontal
runs. Scaling the SVG can change how a viewer rasterises the edges.

## Collision model

Fix the profile, symmetry, palette and layout, including the sizing rule. Each cell occupies at
least one pixel, every grid has a filled cell and foregrounds are distinct.
The unscaled RGB8 pixels therefore identify the grid and the selected
foreground. This argument excludes cropping, resampling, lossy compression
and display transformations.

Let `B` be the number of independent pattern bits before blank handling.
For a palette of `C` colours, `BlocksV1` encodes `2^B * C` different
images. The other profiles encode `(2^B - 1) * C` after blank handling.
At most `2^512` can be reached from a 512-bit digest.

Assume independent uniform hash outputs for distinct inputs. Given two
distinct identity digests, every `BlocksV1` pattern has probability
`1 / 2^B`. In the other profiles the centre-only grid has probability `2 / 2^B`
for each draw because two bit strings produce it. Every other nonempty
grid has probability `1 / 2^B`. Each grid's probability splits evenly
among `C` colours. Summing the squared image probabilities gives `q`,
the conditional probability that two images match exactly.

For two distinct identity frames, include the probability `d` that the
digests match. For `n` distinct frames, the union bound follows by counting
pairs. Here `^` denotes exponentiation.

```text
q = 2^(-B) / C                      for BlocksV1
q = (2^(-B) + 2^(1 - 2*B)) / C     for the other profiles
d = 2^(-512)
p = d + (1 - d) * q
Pr(any exact match) <= min(1, n * (n - 1) * p / 2)
```

With 64 colours and one billion distinct frames, the bounds round to
the following values.

| Profile | Symmetry | Independent bits | Upper bound, rounded |
| --- | --- | ---: | ---: |
| `AvatarV1` | Horizontal or vertical | 120 | `5.88e-21` |
| `AvatarV1` | None | 225 | `1.45e-52` |
| `DenseV1` | Horizontal or vertical | 378 | `1.27e-98` |
| `DenseV1` | None | 729 | `3.73e-137` |
| `BlocksV1` | Horizontal or vertical | 125 | `1.84e-22` |
| `BlocksV1` | None | 225 | `1.45e-52` |
| `ClassicV1` | Horizontal or vertical | 15 | 1 |
| `ClassicV1` | None | 25 | 1 |

A mirrored `ClassicV1` image has just 32,767 nonempty shapes and
2,097,088 shape and colour combinations with 64 colours. A mirrored
`BlocksV1` image still has only 15 coarse silhouette bits. The other
110 pattern bits depend on retaining the small markings.

`VisualConfig::require_pattern_bits` and `--min-pattern-bits` check
`min(B, 512)`, excluding colour. This measures encoding capacity.
It cannot increase the entropy of an input or distinguish repeated seeds.

These estimates describe accidental exact matches. Someone searching
for *any* matching pair has a different task from someone trying to match
a *particular* image. For example, generic collision search on the default
configuration takes roughly `2^63` classical queries or `2^42` idealised
[quantum queries](https://arxiv.org/abs/quant-ph/9705002). For mirrored
`DenseV1` with 64 colours the corresponding estimates are `2^192` and
`2^128`. For a fixed target with per-trial probability `t`, generic search
scales as `1/t` classically or `1/sqrt(t)` with ideal quantum search.

Query counts say nothing about how often people confuse similar avatars.
Never use a visual match to authenticate an identity.

## Conformance tests

Use [conformance-v1.json](../tests/conformance-v1.json) to check a port.

1. Decode `namespace_hex` and `seed_hex` for each identity. Repeat the
   decoded seed `repeat` times before computing its length. Compare the
   full digest with `digest_hex`.
2. Derive the digest for `visual_input` once. For each visual case, select
   the given profile, symmetry and ordered palette. Check `foreground_rgb8`,
   `background_rgb8` and `rows`. Each row starts at the left edge and uses
   `1` for foreground.
3. Render at the specified `edge` and `margin`. Compute SHA3-512 over the
   tightly packed RGB8 bytes alone and compare with `rgb8_sha3_512`.
   Exclude identity framing, row padding and image container bytes.

From the repository root, run `python3 scripts/generate-vectors.py --check`
to compare the JSON and Rust fixtures with the Python reference. It uses
`hashlib` and shares the offline palette generator. Matching these cases
does not establish equivalence for all inputs.

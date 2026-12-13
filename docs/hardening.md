# Engineering ledger

Baseline: branch `feat/collision-resistant-identicons`, commit
`5feda631c4137ee38dbcf0d40e2ecb15a3dc843f915d1e659a4742e977dc792b`.

| Phase | State | Evidence or open work |
| --- | --- | --- |
| 0. Baseline | Measured | Rust 1.85, 23 existing tests passed in release mode. CI run 49155873096 passed on the baseline. |
| 1. Digest | In progress | Typed SHA3-512 with namespace framing and independent vectors. Visual and CLI entry points still use v1 at this checkpoint. |
| 2–3. Visual formats and colour | Pending | Preserve v1 pixels and characterize the new mappings. |
| 4–7. Portability, APIs, rendering and dependencies | Pending | Core feature graph and bounded rendering paths. |
| 8–9. Verification and benchmarks | Pending | Extend existing tests, add fuzzing and reproducible comparisons. |
| 10–12. Review and release engineering | Pending | Security review, compatibility and qualification. |

The baseline always links BLAKE3 and PNG, enables BLAKE3's default `std`
feature and materializes a 529,200-byte RGB frame plus a 72-byte colour
span before writing a PNG. Its 15 row masks already use compact storage.
A contact sheet of seeds 0–23 shows that resampling the 420 px images to
16–24 px blends background and foreground heavily. Keep square native
cells in the new renderer and qualify native sizes individually.
Prior workflow runs failed during SHA-256 checkout and later on Clippy
and the Windows-compatible empty-stdout assertion. The baseline uses
`GIT_DEFAULT_HASH=sha256` for checkout. It regenerates the lockfile in CI.

## Baseline measurement

AMD EPYC 9V45, Linux x86_64, Rust 1.85.0, existing release profile, one
process, `std::hint::black_box`, monotonic time, 100 warmup operations,
fixed byte 0x42, one sample per case. The figure for seed generation
includes v1 visual derivation.

| Operation | Baseline latency |
| --- | ---: |
| Seed 0 / 16 / 32 / 64 bytes | 262 / 265 / 260 / 291 ns |
| Seed 256 B / 1 KiB | 574 ns / 1.86 µs |
| Seed 64 KiB / 1 MiB | 19.2 µs / 281 µs |
| Allocating RGB 420 px | 5.58 µs |
| Allocating PNG 420 px | 935 µs |

## Identity v1 byte format

Hash the following bytes with FIPS 202 SHA3-512:

    ASCII "identicon", 00, 01, 01, 01
    namespace length (unsigned 64-bit big endian)
    namespace bytes
    seed length (unsigned 64-bit big endian)
    seed bytes

The three bytes after 00 denote framing v1, algorithm SHA3-512, and the
identity domain. Lengths count bytes and an empty field has eight zero
length bytes. Neither field is normalized or implicitly serialized.
Callers must canonically encode structured fields, and should choose a
stable application-specific namespace to avoid cross-application digest
equality. Public namespaces and deterministic hashing do not prevent
dictionary recovery of guessable input. Streaming requires the byte
length up front so every chunk partition has an identical encoding.

The 512-bit digest gives generic ideal-hash query costs of roughly
2^256 for classical collisions and 2^512 for classical preimages and
second preimages of ordinary fixed messages. Idealized quantum queries
are roughly 2^(512/3) for non-targeted collisions and 2^256 for fixed
targets, assuming access to the requisite coherent oracle and memory.
Query counts do not measure real hardware costs. These estimates do
not apply to the separately derived graphical outputs or assert
immunity to future cryptanalysis.

SHA3-384 has less margin (around 128 bits for generic quantum
collisions). SHAKE256 and cSHAKE256 have a fixed 512-bit sponge capacity,
so extending their output is not equivalent to obtaining the guarantees
of a 512-bit SHA3 digest with capacity 1024. The v1 BLAKE3 mode remains a
compatibility baseline with a 256-bit digest. RustCrypto sha3 0.12
declares Rust 1.85 and keeps allocation optional. The locked resolution
uses keccak 0.2.2 because 0.2.3 requires Rust 1.89.

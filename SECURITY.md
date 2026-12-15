# Security policy

## Report a vulnerability

Email [dev@nelsondominguez.de](mailto:dev@nelsondominguez.de) or use
[GitHub private vulnerability reporting](https://github.com/ekkolon/identicons/security/advisories/new)
if it is available. Please coordinate disclosure with the maintainer
before posting details publicly.

Include as much of the following as you can.

- The affected package (`identicons` or `identicons-cli`) and version or commit
- The target platform, Rust version and enabled Cargo features
- Steps to reproduce the issue using synthetic data
- What you expected, what happened and who could be affected

Remove real identifiers, credentials and keys from the example and any logs.

## Versions

During pre-1.0 development, please check the current development branch
or the latest available release of the affected package. Reports about
older versions are also welcome. The library and CLI ship separately.

## Choosing and checking identities

An avatar helps people recognise an account. Similar images are easy to
confuse, and different inputs can produce identical pixels. Never use an
avatar to authenticate a person, device or key.

For an integrity check, obtain the expected digest and format identifier
through an authenticated channel. Recompute the digest from the same
namespace and seed bytes and compare all 64 bytes. Parsing a hex string
only checks its representation. Anyone who can replace both the data and
the reference digest can make the check pass.

`IdentityDigest` is an unkeyed SHA3-512 fingerprint. Do not use it to
store passwords, derive keys, sign messages or authenticate a sender.

## Protecting personal data

Anyone who knows the namespace can try likely seeds and compare the
resulting digest or avatar. Prefer an opaque, randomly assigned identifier
to an email address, username or other predictable personal data.

Treat namespaces as public labels. Keep application secrets out of them.
Use separate namespaces for different kinds of identifiers. In the same
namespace, the number `42` and the text `42` intentionally have the same
digest. If a seed combines several fields, encode their boundaries
unambiguously before passing it to the library.

Starting with the first release after 0.2.0, `Debug` redacts
`IdentityDigest`, including inside `Identicon`. Explicit formatting with
`Display`, raw bytes and hex conversions still disclose the identifier.
Avoid logging the avatar itself when it could link records.

The CLI can expose arguments through shell history and process listings.
`--info` and `--info-json` print the full digest, so consider what your logs retain.

## Limits for applications

- Bound input length and concurrent work. Hashing time grows with the
  number of input bytes, even when the input is streamed. CLI standard
  input requires a declared length and EOF; a stalled producer can still
  block the process.
- Choose an image size budget. At the maximum edge of 8,192 pixels, a
  packed indexed buffer needs 8 MiB, RGB8 needs 192 MiB and opaque
  RGBA8 needs 256 MiB. Four concurrent full RGBA8 renders alone can
  consume 1 GiB. Enforce an edge limit before allocating. Account for
  row padding, output buffers and concurrent encoders separately.
  One RGB8 row needs 24 KiB. Streaming
  PNG also requires memory for the encoder and destination. The library
  reserves its scanline and collected PNG output fallibly, but the encoder
  may still allocate infallibly. A returned `Result` is not a guarantee of
  recovery from every out-of-memory condition.
- Handle write failures. A writer can receive part of an image before
  returning an error. When replacing a file, stage output and check the
  result of the final flush before replacing the destination.

The [CLI](https://github.com/ekkolon/identicons/tree/main/cli#write-a-file-or-pipe-the-result) stages named
output by default and refuses existing destinations unless replacement
is explicitly requested. Keep input and output paths stable during the command.
The alias check does not lock the filesystem, and `--in-place` writes
directly to the destination.

See the [collision model](docs/formats.md#collision-model) for the
assumptions behind exact-image probabilities and the
[verification guide](https://github.com/ekkolon/identicons/blob/main/verification/README.md) for the scope of the proofs.

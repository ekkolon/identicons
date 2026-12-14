# Security policy

Report suspected vulnerabilities privately through
[GitHub security reporting](https://github.com/ekkolon/identicons/security/advisories/new)
if enabled, or contact the maintainer at dev@nelsondominguez.de. Include
the crate or commit version, enabled features, target platform, input
conditions and impact. Keep real identifiers, keys and credentials out
of the report. Coordinate public disclosure with the maintainer.

## Supported versions

During pre-1.0 development, report issues against the development branch
or the latest published release of each package. Reports about older
versions are welcome. Include the package name, since the library and CLI
ship separately.

## Identity and display

The full, versioned SHA3-512 digest is a deterministic fingerprint of exact
namespace and seed bytes. To verify input integrity, recompute the full
digest with the same namespace and compare it with a trusted reference
digest obtained through an authenticated channel. Parsing bytes or hex
checks the representation alone. Do not compare images to authenticate users,
keys or devices. Exact-image bounds apply only with an unchanged raster,
profile and palette. Visual approximation, resizing or colour perception
can make images much easier to confuse.

In the idealized hash model, the digest's generic classical collision
and preimage costs are approximately 2^256 and 2^512 queries. Generic
quantum collision and preimage estimates are approximately 2^(512/3)
and 2^256 queries assuming access to the requisite coherent resources.
Second-preimage estimates for ordinary fixed messages have the same
exponents as preimage search. These are query estimates and do not price
circuit depth, memory or actual machines. They are not claims of formal
verification or of independent cryptographic audit.

Public namespaces prevent accidental correlation by direct digest equality
when the same input is used under distinct namespace byte strings.
Anyone who can guess inputs can re-derive their digests under known
namespaces. Use opaque identifiers when public input recovery matters.
Do not use the digest as a password hash, MAC, key derivation function or
signature. Canonically frame structured application inputs before hashing.

## Resource limits

Hashing is linear in input bytes. Cap untrusted streams for the service
using the library. Core derivation works without a heap. The renderer
limits the raster edge to 8192 pixels and checks the full buffer size
before rendering. For public endpoints, choose a smaller budget that
accounts for request concurrency. Use caller-owned scanlines or streaming
PNG where a full RGB buffer is undesirable. Encoder or writer failure may
leave a partial stream. The CLI stages named output before publishing
by default. Applications writing through the library can stage output
the same way when they require replacement after a successful encode.

[Format and collision specification](docs/formats.md)

# Contributing

Changes should be small enough to review independently. Explain the problem,
the proposed contract and the evidence that the change is correct.

## Development

The library and CLI require Rust 1.85 or later. Run the checks in the
[maintainer guide](https://github.com/ekkolon/identicons/blob/main/docs/hardening.md)
with stable Rust before opening a pull request.

- Keep the library allocation-free without Cargo features and preserve
  CLI dependency isolation.
- Preserve the V1 format and its fixed conformance vectors. Investigate
  unexpected changes before updating fixtures.
- Include regression tests for defects and doctests for public API changes.
- Measure performance changes against a recorded baseline.
- Use Conventional Commits and include the reason for non-obvious changes.

Public API changes must account for SemVer, feature combinations and the
minimum supported Rust version. The V1 format is versioned independently
of the Cargo package.

Release preparation and publication are maintainer tasks. Follow the
[release guide](https://github.com/ekkolon/identicons/blob/main/docs/releases.md)
for version changes, signed tags and release qualification.

## Security

Report vulnerabilities privately as described in the
[security policy](https://github.com/ekkolon/identicons/blob/main/SECURITY.md).

## Licensing

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this project, as defined in the Apache License,
Version 2.0, shall be dual-licensed under the
[MIT License](LICENSE-MIT) or [Apache License, Version 2.0](LICENSE-APACHE),
without additional terms or conditions.

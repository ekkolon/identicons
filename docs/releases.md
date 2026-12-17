# Releasing identicons

This guide is for maintainers. The library and CLI are released together
with the same Cargo package version. V1 identity and visual formats are
versioned separately.

## Repository prerequisites

- Protect the main branch and require the standard CI jobs. Protect release
  tags matching `v*` against updates and deletion.
- Configure the `release` environment to permit release tags only. Enable
  required reviewers and disable administrator bypass when the repository
  plan supports those controls.
- Configure Trusted Publishing for both crates using repository
  `ekkolon/identicons`, workflow `publish.yml` and environment `release`.
  Both crates already exist; do not create or store a publishing API token.
- Under Settings > Actions > General, permit GitHub Actions to create pull
  requests. The preparation workflow opens a PR but does not approve or
  merge it. Approve the generated PR's CI run if GitHub requires it.
- Under Settings > General > Releases, enable release immutability.

The workflow token cannot read the administration-only immutability
setting. Confirm it with an administrator's GitHub CLI session, then set
the nonsecret repository variable used by the publication preflight:

```sh
gh api repos/ekkolon/identicons/immutable-releases --jq '.enabled'
gh variable set RELEASE_IMMUTABILITY_CONFIRMED --body true
```

Run the second command only if the first reports `true`. Clear the variable
before disabling immutability. The finalizer also checks the actual
immutable release and verifies its release attestation. The variable is a
maintainer assertion, not a substitute for the repository setting.

The release signing key must be publicly available from the GitHub
account and authorized in `scripts/verify-release-tag.py`. The pinned
fingerprint is the key used for the qualified alpha.2 release. Rotate keys
through a reviewed change; never pass a signing fingerprint as a workflow
input. The private key remains on the maintainer's machine.

## Prepare a release

Choose the next SemVer version. Examples: `0.2.0-rc.1`, `0.2.0`, `0.2.1`
or `0.3.0-beta.1`. The policy accepts regular versions and numbered alpha,
beta and release candidate versions. It rejects build metadata, leading
zeros, downgrades and reused tags. The project currently releases a
single, monotonically increasing version line from main.

```sh
gh workflow run release-prepare.yml --ref main -f version=0.2.0-rc.1
```

The workflow creates a release branch and PR with synchronized manifests,
workspace and fuzz lockfiles, exact internal dependency requirements
and a changelog draft. It leaves external dependency versions, Rust
sources, conformance vectors and README installation commands unchanged.
The commands install stable releases. Select prereleases explicitly
when testing a release candidate.

For a regular release, the workflow carries forward the notes of earlier
prereleases of the same version. Review the generated notes, including
breaking changes, compatibility and minimum supported Rust version.

The workflow may be retried if the branch was pushed but PR creation failed.
It reuses the branch only when its prepared tree and parent match; it
does not overwrite a changed branch or reopen a closed PR.

Review and rebase-merge the PR after required CI succeeds. The preparation
workflow does not create a tag or publish.

## Sign the release

Use the merged commit, not the pre-merge release branch. Confirm the
working tree is clean and the selected version matches both manifests:

```sh
git switch main
git pull --ff-only
test -z "$(git status --porcelain)"
version="$(python3 scripts/check-release-version.py)"
tag="v$version"
python3 scripts/check-release-version.py --tag "$tag"
git tag -s "$tag" -m "Release $version"
git tag -v "$tag"
git push origin "$tag"
```

The publication workflow requires an annotated OpenPGP signature from an
authorized fingerprint, an exact tag/version match and a tagged commit in
main's history. Lightweight, unsigned, wrongly signed and CI-only tags
are rejected. Never move a published release tag.

## Qualify and publish

Qualification only:

```sh
gh workflow run publish.yml --ref "$tag" -f publish=false
```

For actual publication, run:

```sh
gh workflow run publish.yml --ref "$tag" -f publish=true
```

Publication always requires explicit dispatch and, where enabled, approval
of the protected environment. No ordinary push or pull request can
publish crates.

The workflow runs standard CI, extended verification and package
qualification. Release packaging uses a pinned Rust/Cargo version; the
existing supported toolchains remain part of the downstream tests.
Qualified source archives are retained as a workflow artifact with a
SHA-256 manifest and a receipt identifying the commit, version, run and
toolchain. The Cargo dry run must preserve the exact archive bytes.

The registry inspection job compares any existing version with both the
registry index checksum and the downloaded archive. It builds and verifies
the missing packages without OIDC permissions. The publishing job then
repackages and checks the exact bytes without running build scripts before
requesting a temporary OIDC credential. Cargo uploads the library before
the CLI. Both registry archives must then match the qualified checksums.

Cargo performs its own packaging during upload. The upload uses
`--no-verify` deliberately: full package verification has already passed
without publishing credentials, and dependency build scripts must not
execute with a registry token. The workflow verifies the resulting registry
bytes again; a mismatch is a release failure, not a
claim that an irreversible upload can be rolled back.

Fresh registry consumers and CLI installations are tested on Rust 1.85
and stable. Only after those checks pass does finalization create a GitHub
draft, attach the verified source archives, `SHA256SUMS` and
`qualification.json`, and publish the immutable release. Prereleases are
not marked as the latest regular release.

## Recover a failed release

Check the failing job before taking action. Prefer rerunning failed jobs
in the original workflow run:

```sh
gh run rerun <run-id> --failed
```

GitHub may take a few seconds to expose a new release attestation.
The finalizer retries only the missing-attestation message for the
expected tag, with up to 60 seconds of cumulative delay. Other errors
stop verification immediately. If indexing takes longer, inspect the
release and retry the failed finalizer on the original run. Keep the
signed tag and all published assets in place. Investigate signature
and checksum failures before retrying.

If a fresh dispatch is necessary, supply the original completed
qualification run ID for the same signed tag. This also lets you reuse a
successful qualification-only run without repeating its tests:

```sh
gh workflow run publish.yml --ref "$tag" \
    -f publish=true -f resume_run_id=<qualification-run-id>
```

The workflow verifies the run's source commit, tag, workflow, completed
qualification jobs and unexpired candidate artifact. Evidence is retained
for up to 90 days, subject to repository retention policy.

| Registry or release state | Recovery |
| --- | --- |
| Neither package exists | Verify and publish both. |
| Exact library exists; CLI absent | Verify the library and publish only the CLI. |
| Both exact packages exist | Skip OIDC authentication and upload; verify and finalize. |
| Version yanked, conflicting checksum or unexpected CLI-only state | Stop for maintainer investigation. |
| Registry installation failed | Fix the qualification issue; retry without republishing. |
| GitHub draft exists with matching assets | Upload missing assets only. |
| Immutable release already exists with all matching assets | Verify it without changing it. |
| Draft has corrupt, incomplete or unexpected assets | Stop; inspect the draft manually. |

Do not use a force upload, move a published tag, yank a version to retry
CI or supply a different run's evidence. If evidence expires or a
repackaged archive differs, investigate and prepare a new version when
necessary. An already published version cannot be replaced.

## Verify the release

Download the four assets from the finalized release, then verify them:

```sh
gh release verify "$tag"
sha256sum --check SHA256SUMS
gh release verify-asset "$tag" "identicons-$version.crate"
gh release verify-asset "$tag" "identicons-cli-$version.crate"
gh release verify-asset "$tag" SHA256SUMS
gh release verify-asset "$tag" qualification.json
```

GitHub's immutable-release attestation binds the release tag, source
commit and asset digests. The qualification receipt records the
packaging run and toolchain. This is release-asset provenance, not a claim
of a SLSA build level or independent cryptographic review.

The [published package qualification](https://github.com/ekkolon/identicons/blob/main/.github/workflows/registry-check.yml)
can be rerun independently from the released tag. It has no publication
permissions.

The [recovery rehearsal](https://github.com/ekkolon/identicons/blob/main/.github/workflows/release-rehearsal.yml)
repackages a previously signed, published release and compares its
archives to the registry. It never uploads or creates a release.

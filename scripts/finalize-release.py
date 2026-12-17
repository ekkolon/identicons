"""Finalize a qualified immutable GitHub release without replacing assets."""

import argparse
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

from release_artifacts import digest, load_evidence, publication_plan
from release_common import release_notes


def gh(*args, input=None):
    return subprocess.check_output(
        ["gh", *args], input=input, text=True
    )


def api(path, method="GET", data=None, paginate=False):
    args = ["api", path, "--method", method]
    if paginate:
        args += ["--paginate", "--slurp"]
    if data is not None:
        args += ["--input", "-"]
    return json.loads(gh(*args, input=json.dumps(data) if data is not None else None))


def find_release(releases, tag):
    matches = [r for r in releases if r["tag_name"] == tag]
    if len(matches) > 1:
        raise ValueError("multiple releases for the same tag")
    return matches[0] if matches else None


def asset_plan(assets, expected):
    found = {}
    for asset in assets:
        name = asset["name"]
        if name in found or name not in expected:
            raise ValueError(f"unexpected or duplicate release asset: {name}")
        if asset.get("state") != "uploaded":
            raise ValueError(f"release asset is not completely uploaded: {name}")
        if asset.get("digest") != "sha256:" + expected[name]:
            raise ValueError(f"release asset checksum mismatch: {name}")
        found[name] = asset
    return tuple(sorted(set(expected) - set(found)))


def check_release(release, tag, prerelease):
    if (release.get("tag_name") != tag
            or release.get("prerelease") is not prerelease):
        raise ValueError("release tag or prerelease flag differs from intent")
    if not release.get("draft") and release.get("immutable") is not True:
        raise ValueError("existing published release is not immutable")


def verify_release(tag, repo):
    """Allow GitHub to index the attestation after publishing an immutable release."""
    pending = re.compile(
        rf"no attestations for tag {re.escape(tag)} \(sha256:[0-9a-f]{{64}}\)"
    )
    command = ["gh", "release", "verify", tag, "--repo", repo]
    for delay in (2, 4, 8, 16, 30, None):
        try:
            result = subprocess.run(command, check=True, stderr=subprocess.PIPE, text=True)
        except subprocess.CalledProcessError as error:
            message = (error.stderr or "").strip()
            if message:
                print(message, file=sys.stderr)
            if delay is None or error.returncode != 1 or not pending.fullmatch(message):
                raise
            print(f"Waiting {delay}s for the release attestation", file=sys.stderr)
            time.sleep(delay)
        else:
            if result.stderr:
                print(result.stderr, file=sys.stderr, end="")
            return


def finalize(directory):
    receipt = load_evidence(directory)
    if publication_plan(receipt):
        raise ValueError("both exact registry packages must be published before finalization")
    version = receipt["version"]
    tag = "v" + version
    prerelease = "-" in version
    repo = os.environ["GITHUB_REPOSITORY"]
    base = f"repos/{repo}/releases"
    expected = {p.name: digest(p.read_bytes()) for p in directory.iterdir()}
    notes = release_notes(version) + (
        "\n### Release verification\n\n"
        f"- Source commit: {receipt['commit']}\n"
        f"- Qualification: https://github.com/{repo}/actions/runs/"
        f"{receipt['qualification_run']}\n"
        "- Attached crate archives match the crates.io index and downloaded bytes.\n"
        "- SHA256SUMS covers the two source archives; qualification.json records their origin.\n"
    )
    releases = [r for page in api(base + "?per_page=100", paginate=True) for r in page]
    release = find_release(releases, tag)
    if release is None:
        release = api(base, "POST", {
            "tag_name": tag, "name": tag, "body": notes, "draft": True,
            "prerelease": prerelease, "make_latest": "false",
        })
    check_release(release, tag, prerelease)
    release_path = f"{base}/{release['id']}"
    missing = asset_plan(release["assets"], expected)
    if missing and not release["draft"]:
        raise ValueError("immutable release is missing required assets")
    for name in missing:
        # Never use --clobber. A mismatched draft must be reviewed manually.
        gh("release", "upload", tag, str(directory / name), "--repo", repo)
    release = api(release_path)
    check_release(release, tag, prerelease)
    if asset_plan(release["assets"], expected):
        raise ValueError("release is missing one or more assets")
    if release["draft"]:
        release = api(release_path, "PATCH", {
            "draft": False, "name": tag, "body": notes,
            "prerelease": prerelease,
            # Let GitHub compare stable SemVer releases; prereleases never
            # replace the regular latest release.
            "make_latest": "false" if prerelease else "legacy",
        })
    check_release(release, tag, prerelease)
    if release.get("draft") or asset_plan(release["assets"], expected):
        raise ValueError("release did not finalize with the complete asset set")
    # GitHub automatically issues a release attestation for immutable releases.
    # Verify both the release and the exact local bytes against it.
    verify_release(tag, repo)
    for name in sorted(expected):
        subprocess.run(
            ["gh", "release", "verify-asset", tag, str(directory / name), "--repo", repo],
            check=True,
        )
    print(f"Verified immutable release {release['html_url']}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    try:
        finalize(args.directory)
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

"""Bind publication to the qualified crate archives and registry checksums."""

import argparse
import hashlib
import json
import os
import re
import subprocess
import time
import urllib.error
import urllib.request
from pathlib import Path

from release_common import PACKAGES, ROOT, check_version, git, version_key

SCHEMA = 1
TOOLCHAIN = "1.100.1"
DIGEST = re.compile(r"[0-9a-f]{64}")
USER_AGENT = "identicons-release/1 (https://github.com/ekkolon/identicons)"
MAX_DOWNLOAD = 32 * 1024 * 1024


def digest(data):
    return hashlib.sha256(data).hexdigest()


def filename(package, version):
    if package not in PACKAGES:
        raise ValueError("unexpected package")
    version_key(version)
    return f"{package}-{version}.crate"


def package_path(package, version, root=ROOT):
    return root / "target" / "package" / filename(package, version)


def command(*args, root=ROOT):
    subprocess.run(args, cwd=root, check=True)


def toolchain():
    return {
        name: subprocess.check_output(
            [name, "+" + TOOLCHAIN, "--version"], text=True
        ).strip()
        for name in ("cargo", "rustc")
    }


def qualify(output, root=ROOT):
    version = check_version(root)
    output.mkdir(parents=True, exist_ok=False)
    checksums = {}
    for package in PACKAGES:
        name = filename(package, version)
        path = package_path(package, version, root)
        data = path.read_bytes()
        checksums[name] = digest(data)
        (output / name).write_bytes(data)
    receipt = {
        "schema": SCHEMA,
        "repository": os.environ["GITHUB_REPOSITORY"],
        "commit": git("rev-parse", "HEAD", root=root),
        "version": version,
        "qualification_run": os.environ["GITHUB_RUN_ID"],
        "qualification_attempt": os.environ["GITHUB_RUN_ATTEMPT"],
        "toolchain": toolchain(),
        "sha256": checksums,
    }
    (output / "qualification.json").write_text(
        json.dumps(receipt, sort_keys=True, indent=2) + "\n", encoding="utf-8"
    )
    write_sums(output, checksums)


def write_sums(output, checksums):
    (output / "SHA256SUMS").write_text(
        "".join(f"{value}  {name}\n" for name, value in sorted(checksums.items())),
        encoding="utf-8",
    )


def load_evidence(directory, root=ROOT):
    version = check_version(root)
    receipt = json.loads((directory / "qualification.json").read_text(encoding="utf-8"))
    if (receipt.get("schema") != SCHEMA
            or receipt.get("repository") != os.environ["GITHUB_REPOSITORY"]
            or receipt.get("commit") != git("rev-parse", "HEAD", root=root)
            or receipt.get("version") != version
            or receipt.get("qualification_run") != os.environ["EVIDENCE_RUN_ID"]):
        raise ValueError("qualification evidence does not belong to this release")
    checksums = receipt["sha256"]
    expected = {filename(p, version) for p in PACKAGES}
    if set(checksums) != expected:
        raise ValueError("qualification evidence has an unexpected package set")
    if set(p.name for p in directory.iterdir()) != expected | {
        "qualification.json", "SHA256SUMS"
    }:
        raise ValueError("unexpected files in qualification artifact")
    for name, checksum in checksums.items():
        if not isinstance(checksum, str) or not DIGEST.fullmatch(checksum):
            raise ValueError("invalid package checksum")
        if digest((directory / name).read_bytes()) != checksum:
            raise ValueError(f"qualification artifact checksum mismatch: {name}")
    sums = "".join(f"{value}  {name}\n" for name, value in sorted(checksums.items()))
    if (directory / "SHA256SUMS").read_text(encoding="utf-8") != sums:
        raise ValueError("invalid checksum manifest")
    return receipt


def fetch(url, not_found=False):
    request = urllib.request.Request(
        url, headers={"User-Agent": USER_AGENT, "Cache-Control": "no-cache"}
    )
    for attempt in range(4):
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                if response.geturl() != url:
                    raise ValueError("unexpected registry redirect")
                data = response.read(MAX_DOWNLOAD + 1)
                if len(data) > MAX_DOWNLOAD:
                    raise ValueError("registry response exceeds size limit")
                return data
        except urllib.error.HTTPError as exc:
            if exc.code == 404 and not_found:
                return None
            if exc.code not in (429, 500, 502, 503, 504) or attempt == 3:
                raise
        except (urllib.error.URLError, TimeoutError):
            if attempt == 3:
                raise
        time.sleep(2 ** attempt)
    raise AssertionError("unreachable")


def index_record(package, version, get=fetch):
    filename(package, version)
    path = f"{package[:2]}/{package[2:4]}/{package}"
    data = get("https://index.crates.io/" + path, not_found=True)
    if data is None:
        # Both packages already exist. A missing entire index entry is not
        # proof that a new version can safely be uploaded.
        raise ValueError(f"registry index entry unavailable: {package}")
    rows = [json.loads(line) for line in data.splitlines() if line.strip()]
    if not rows or any(row.get("name") != package for row in rows):
        raise ValueError(f"invalid registry index entry: {package}")
    matches = [row for row in rows if row.get("vers") == version]
    if len(matches) > 1:
        raise ValueError(f"duplicate registry index record: {package}")
    if not matches:
        return None
    row = matches[0]
    if row.get("yanked") is not False:
        raise ValueError(f"published version is yanked or invalid: {package}")
    if not isinstance(row.get("cksum"), str) or not DIGEST.fullmatch(row["cksum"]):
        raise ValueError(f"invalid registry checksum: {package}")
    return row


def verify_registry(package, receipt, get=fetch):
    version = receipt["version"]
    name = filename(package, version)
    row = index_record(package, version, get)
    if row is None:
        return False
    expected = receipt["sha256"][name]
    if row["cksum"] != expected:
        raise ValueError(f"existing registry version differs from qualified archive: {name}")
    data = get(f"https://static.crates.io/crates/{package}/{name}")
    if digest(data) != expected:
        raise ValueError(f"downloaded registry archive checksum mismatch: {name}")
    return True


def publication_plan(receipt, get=fetch):
    states = [verify_registry(package, receipt, get) for package in PACKAGES]
    if states == [False, True]:
        raise ValueError("CLI is published without the qualified library")
    return tuple(package for package, exists in zip(PACKAGES, states) if not exists)


def cargo_args(operation, missing, verify=True):
    if not missing:
        raise ValueError("nothing to package or publish")
    if missing == PACKAGES:
        selector = ["--workspace"]
    elif missing in (("identicons-cli",),):
        selector = ["-p", missing[0]]
    else:
        raise ValueError("invalid publication plan")
    args = [
        "cargo", "+" + TOOLCHAIN, operation, *selector,
        "--locked", "--all-features", "--registry", "crates-io",
    ]
    if operation == "publish" or not verify:
        # Package verification already ran without publication permissions.
        # Do not execute dependency build scripts with a registry token.
        args.append("--no-verify")
    return args


def compare_local(receipt, packages, root=ROOT):
    for package in packages:
        name = filename(package, receipt["version"])
        path = package_path(package, receipt["version"], root)
        if digest(path.read_bytes()) != receipt["sha256"][name]:
            raise ValueError(f"repackaged archive differs from qualified archive: {name}")


def check_toolchain(receipt):
    if receipt["toolchain"] != toolchain():
        raise ValueError("release toolchain differs from qualification")


def prepackage(receipt, missing, root=ROOT, verify=True):
    check_toolchain(receipt)
    if missing:
        command(*cargo_args("package", missing, verify=verify), root=root)
        compare_local(receipt, missing, root)


def publish(receipt, root=ROOT):
    check_toolchain(receipt)
    missing = publication_plan(receipt)
    if missing:
        # Recheck the exact bytes immediately before Cargo's own packaging
        # and upload. Cargo remains responsible for registry authentication.
        compare_local(receipt, missing, root)
        command(*cargo_args("publish", missing), root=root)
        compare_local(receipt, missing, root)
    else:
        print("Both exact archives already published; no upload required.")
    # Cargo waits for indexing, but allow bounded CDN propagation.
    for attempt in range(12):
        if not publication_plan(receipt):
            return
        time.sleep(5)
    raise ValueError("registry did not expose both qualified archives in time")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("qualify", "plan", "prepackage", "publish", "verify"))
    parser.add_argument("directory", type=Path)
    parser.add_argument("--no-verify", action="store_true",
                        help="Repackage without running builds after read-only qualification")
    args = parser.parse_args()
    if args.no_verify and args.operation != "prepackage":
        parser.error("--no-verify is only valid for prepackage")
    try:
        if args.operation == "qualify":
            qualify(args.directory)
            return
        receipt = load_evidence(args.directory)
        if args.operation == "plan":
            missing = publication_plan(receipt)
            print("upload_required=" + ("true" if missing else "false"))
        elif args.operation == "prepackage":
            prepackage(receipt, publication_plan(receipt), verify=not args.no_verify)
        elif args.operation == "publish":
            publish(receipt)
        elif publication_plan(receipt):
            raise ValueError("registry is missing one or more qualified packages")
        else:
            print("Both registry archives match the qualified SHA-256 checksums")
    except (ValueError, OSError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

"""Require an annotated OpenPGP release tag signed by an authorized key."""

import argparse
import os
import subprocess
import tempfile
from pathlib import Path

from release_common import ROOT, check_version, git

# Pin the signing fingerprint used for the qualified alpha.2 release.
# Rotate through a reviewed change to main, not a workflow input.
SIGNERS = frozenset({"6F08B912D5973F967BBB0DC7E631286005CE287B"})


def verify(tag, key_file, root=ROOT, signers=SIGNERS):
    version = check_version(root, tag)
    if version.startswith("0.0.0-alpha."):
        raise ValueError("CI-only package versions cannot be published")
    ref = "refs/tags/" + tag
    if git("cat-file", "-t", ref, root=root) != "tag":
        raise ValueError("release tag must be annotated")
    raw = git("cat-file", "-p", ref, root=root)
    headers = raw.split("\n\n", 1)[0].splitlines()
    head = git("rev-parse", "HEAD", root=root)
    if headers[:3] != [f"object {head}", "type commit", f"tag {tag}"]:
        raise ValueError("release tag must directly name the checked-out commit")
    subprocess.run(
        ["git", "merge-base", "--is-ancestor", head, "refs/remotes/origin/main"],
        cwd=root, check=True,
    )
    with tempfile.TemporaryDirectory() as home:
        env = dict(os.environ, GNUPGHOME=home)
        subprocess.run(
            ["gpg", "--batch", "--import", str(key_file)],
            env=env, check=True, stdout=subprocess.DEVNULL,
        )
        result = subprocess.run(
            ["git", "-c", "gpg.format=openpgp", "-c", "gpg.program=gpg",
             "verify-tag", "--raw", ref],
            cwd=root, env=env, text=True, capture_output=True,
        )
        statuses = [
            line.removeprefix("[GNUPG:] ").split()
            for line in result.stderr.splitlines() if line.startswith("[GNUPG:] ")
        ]
        valid = [s for s in statuses if s and s[0] == "VALIDSIG"]
        rejected = {"BADSIG", "ERRSIG", "EXPSIG", "EXPKEYSIG", "REVKEYSIG",
                    "KEYEXPIRED", "SIGEXPIRED", "NO_PUBKEY"}
        if (result.returncode or len(valid) != 1 or len(valid[0]) < 10
                or valid[0][1].upper() not in signers
                or valid[0][8] not in {"8", "9", "10"}
                or any(s and s[0] in rejected for s in statuses)):
            raise ValueError("release signature is invalid or signer is not authorized")
        print(f"Verified {tag} at {head} with {valid[0][1]}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", required=True)
    parser.add_argument("--key-file", type=Path, required=True)
    args = parser.parse_args()
    try:
        verify(args.tag, args.key_file)
    except (ValueError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))


if __name__ == "__main__":
    main()

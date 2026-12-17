"""Release regression tests: no network requests, credentials or uploads."""

import importlib.util
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import release_artifacts as artifacts
from release_common import ROOT, check_version, git, manifest, version_key


def load(name):
    spec = importlib.util.spec_from_file_location(name, ROOT / "scripts" / (name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


prepare = load("prepare-release")
signature = load("verify-release-tag")
resume = load("check-release-resume")
finalize = load("finalize-release")


class Repository(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for path in (*prepare.FILES, "README.md", "cli/README.md"):
            dest = self.root / path
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / path, dest)
        self.version = check_version(self.root)
        self.tag = "v" + self.version
        self.git("init", "--object-format=sha1", "-b", "main")
        self.git("config", "user.name", "Release Test")
        self.git("config", "user.email", "release-test@example.invalid")
        self.git("add", ".")
        self.git("commit", "-m", "fixture")
        self.git("tag", self.tag)
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")

    def git(self, *args, **kwargs):
        return subprocess.check_output(
            ["git", *args], cwd=self.root, text=True, **kwargs
        ).strip()

    def commit(self, subject, body=""):
        self.git("commit", "--allow-empty", "-m", subject, "-m", body)
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")

    def next_version(self):
        major, minor, patch_number, _, _ = version_key(self.version)
        return f"{major}.{minor}.{patch_number + 1}-alpha.1"

    def test_prepare_updates_only_local_versions(self):
        old_root_lock = manifest(self.root / "Cargo.lock")
        old_fuzz_lock = manifest(self.root / "fuzz/Cargo.lock")
        self.commit("feat(render): new operation")
        self.commit("fix!: correct behavior")
        self.commit("refactor: change API", "BREAKING CHANGE: new arguments")
        self.commit("chore(release): old release preparation")
        version = self.next_version()
        prepare.prepare(self.root, version)
        self.assertEqual(check_version(self.root, "v" + version), version)
        self.assertEqual(set(self.git("diff", "--name-only").splitlines()), set(prepare.FILES))
        for path, old in (("Cargo.lock", old_root_lock), ("fuzz/Cargo.lock", old_fuzz_lock)):
            new = manifest(self.root / path)
            self.assertEqual(
                [p for p in old["package"] if "source" in p],
                [p for p in new["package"] if "source" in p],
            )
        text = (self.root / "CHANGELOG.md").read_text()
        self.assertIn("### Features\n\n- new operation", text)
        self.assertIn("**Breaking:** correct behavior", text)
        self.assertIn("**Breaking:** change API", text)
        self.assertNotIn("old release preparation", text)

    def test_install_commands_stay_unversioned_through_release_preparation(self):
        paths = [self.root / name for name in ("README.md", "cli/README.md")]
        originals = [path.read_text(encoding="utf-8") for path in paths]
        self.assertIn("cargo add identicons --features png", originals[0].splitlines())
        for text in originals:
            self.assertIn("cargo install identicons-cli --locked", text.splitlines())

        prerelease = self.next_version()
        for version in (prerelease, prerelease.split("-", 1)[0]):
            self.commit("feat: example change")
            prepare.prepare(self.root, version)
            for path, original in zip(paths, originals):
                self.assertEqual(path.read_text(encoding="utf-8"), original)
            self.git("commit", "-am", f"chore(release): prepare {version}")
            self.git("tag", "v" + version)

    def test_prepare_after_abandoned_untagged_version(self):
        version = self.next_version()
        prepare.prepare(self.root, version)
        self.git("add", ".")
        self.git("commit", "-m", "chore(release): abandoned version")
        self.commit("fix: recover release")
        major, minor, patch_number, _, _ = version_key(version)
        replacement = f"{major}.{minor}.{patch_number}-alpha.2"
        prepare.prepare(self.root, replacement)
        self.assertEqual(check_version(self.root), replacement)
        self.assertIn("recover release", (self.root / "CHANGELOG.md").read_text())

    def test_reject_dirty_duplicate_and_downgrade(self):
        with self.assertRaises(ValueError):
            prepare.prepare(self.root, self.version)
        version = self.next_version()
        self.git("tag", "v" + version)
        with self.assertRaises(ValueError):
            prepare.prepare(self.root, version)
        self.git("tag", "-d", "v" + version)
        (self.root / "unexpected.txt").write_text("dirty")
        with self.assertRaises(ValueError):
            prepare.prepare(self.root, version)

    def test_reject_version_mismatch_and_duplicate_heading(self):
        with self.assertRaises(ValueError):
            check_version(self.root, "v0.0.0")
        path = self.root / "CHANGELOG.md"
        path.write_text(path.read_text() + f"\n## {self.version}\n\nDuplicate\n")
        with self.assertRaises(ValueError):
            check_version(self.root)

    def test_ci_version_does_not_change_git_head(self):
        head = self.git("rev-parse", "HEAD")
        prepare.prepare(self.root, "0.0.0-alpha.123", ci=True)
        self.assertEqual(check_version(self.root), "0.0.0-alpha.123")
        self.assertEqual(self.git("rev-parse", "HEAD"), head)

    def test_qualification_receipt_is_bound_to_commit_and_archive_bytes(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            checksums = {}
            for package in artifacts.PACKAGES:
                name = artifacts.filename(package, self.version)
                data = package.encode()
                (folder / name).write_bytes(data)
                checksums[name] = artifacts.digest(data)
            receipt = dict(
                schema=1, repository="example/identicons",
                commit=self.git("rev-parse", "HEAD"), version=self.version,
                qualification_run="123", qualification_attempt="1",
                toolchain={}, sha256=checksums,
            )
            (folder / "qualification.json").write_text(json.dumps(receipt))
            artifacts.write_sums(folder, checksums)
            with patch.dict(os.environ, GITHUB_REPOSITORY="example/identicons",
                            EVIDENCE_RUN_ID="123"):
                self.assertEqual(artifacts.load_evidence(folder, self.root), receipt)
                with patch.dict(os.environ, EVIDENCE_RUN_ID="124"):
                    with self.assertRaises(ValueError):
                        artifacts.load_evidence(folder, self.root)
                name = artifacts.filename("identicons", self.version)
                (folder / name).write_bytes(b"tampered")
                with self.assertRaises(ValueError):
                    artifacts.load_evidence(folder, self.root)
                (folder / name).write_bytes(b"identicons")
                (folder / "extra").write_text("unexpected")
                with self.assertRaises(ValueError):
                    artifacts.load_evidence(folder, self.root)
                (folder / "extra").unlink()
                self.commit("fix: changed commit")
                with self.assertRaises(ValueError):
                    artifacts.load_evidence(folder, self.root)

    def test_stable_promotion_retains_prerelease_notes(self):
        if "-" not in self.version:
            self.skipTest("current source version is already regular")
        stable = self.version.split("-", 1)[0]
        self.commit("fix: final corrections")
        prepare.prepare(self.root, stable)
        self.assertEqual(check_version(self.root), stable)
        text = (self.root / "CHANGELOG.md").read_text()
        self.assertIn("### Included prereleases", text)
        self.assertIn(f"#### {self.version}", text)

    def test_annotated_signature_and_ancestry(self):
        self.git("tag", "-d", self.tag)
        with tempfile.TemporaryDirectory() as home:
            env = dict(os.environ, GNUPGHOME=home)
            subprocess.run(
                ["gpg", "--batch", "--passphrase", "", "--quick-generate-key",
                 "Release Test <release-test@example.invalid>", "ed25519", "sign", "1d"],
                env=env, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            )
            listing = subprocess.check_output(
                ["gpg", "--batch", "--with-colons", "--list-keys"], env=env, text=True,
            )
            fingerprint = next(line.split(":")[9] for line in listing.splitlines()
                               if line.startswith("fpr:"))
            key = Path(home) / "key.gpg"
            key.write_bytes(subprocess.check_output(
                ["gpg", "--batch", "--export", fingerprint], env=env
            ))
            # Export outside the repository so the test cannot dirty it.
            self.git("-c", "user.signingkey=" + fingerprint,
                     "tag", "-s", self.tag, "-m", "test", env=env)
            signature.verify(self.tag, key, self.root, {fingerprint})
            with self.assertRaises(ValueError):
                signature.verify(self.tag, key, self.root, {"0" * 40})
            self.commit("fix: newer checkout")
            with self.assertRaises(ValueError):
                signature.verify(self.tag, key, self.root, {fingerprint})
            self.git("tag", "-d", self.tag)
            self.git("tag", self.tag)
            with self.assertRaises(ValueError):
                signature.verify(self.tag, key, self.root, {fingerprint})
            self.git("tag", "-d", self.tag)
            self.git("tag", "-a", self.tag, "-m", "unsigned")
            with self.assertRaises(ValueError):
                signature.verify(self.tag, key, self.root, {fingerprint})


class VersionPolicy(unittest.TestCase):
    def test_semver_order_and_invalid_inputs(self):
        versions = ["0.2.0-alpha.1", "0.2.0-alpha.10", "0.2.0-beta.1",
                    "0.2.0-rc.1", "0.2.0", "0.2.1", "1.0.0"]
        self.assertEqual(sorted(reversed(versions), key=version_key), versions)
        for invalid in ("v1.0.0", "01.0.0", "1.0.0-rc.0", "1.0.0-beta.01",
                        "1.0.0+build", "1.0", "1.0.0\n", "1.0.0;echo"):
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                version_key(invalid)

    def test_changelog_groups_and_escaping(self):
        text = prepare.changelog([
            ("feat(api): new <type>", ""), ("feat(api): new <type>", ""),
            ("fix!: change *output*", ""), ("unknown subject", ""),
        ])
        self.assertEqual(text.count("new"), 1)
        self.assertIn(r"\<type\>", text)
        self.assertIn(r"**Breaking:** change \*output\*", text)
        self.assertIn("### Other changes", text)


class Registry(unittest.TestCase):
    version = "0.2.0-rc.1"

    def setUp(self):
        self.bytes = {p: p.encode() for p in artifacts.PACKAGES}
        self.receipt = {
            "version": self.version,
            "sha256": {artifacts.filename(p, self.version): artifacts.digest(data)
                       for p, data in self.bytes.items()},
        }
        self.records = {}
        self.downloads = dict(self.bytes)

    def add(self, package, **overrides):
        row = dict(name=package, vers=self.version, yanked=False,
                   cksum=artifacts.digest(self.bytes[package]))
        row.update(overrides)
        self.records[package] = row

    def get(self, url, not_found=False):
        if url.startswith("https://index.crates.io/"):
            package = url.rsplit("/", 1)[1]
            rows = [dict(name=package, vers="0.1.0", yanked=False, cksum="0" * 64)]
            if package in self.records:
                rows.append(self.records[package])
            return b"\n".join(json.dumps(row).encode() for row in rows)
        package = url.split("/")[-2]
        return self.downloads[package]

    def test_new_partial_and_complete(self):
        self.assertEqual(artifacts.publication_plan(self.receipt, self.get), artifacts.PACKAGES)
        self.add("identicons")
        self.assertEqual(artifacts.publication_plan(self.receipt, self.get), ("identicons-cli",))
        self.add("identicons-cli")
        self.assertEqual(artifacts.publication_plan(self.receipt, self.get), ())

    def test_cli_without_library_and_conflicting_content(self):
        self.add("identicons-cli")
        with self.assertRaises(ValueError):
            artifacts.publication_plan(self.receipt, self.get)
        self.add("identicons", cksum="0" * 64)
        with self.assertRaises(ValueError):
            artifacts.publication_plan(self.receipt, self.get)

    def test_yanked_corrupt_and_unavailable(self):
        self.add("identicons", yanked=True)
        with self.assertRaises(ValueError):
            artifacts.publication_plan(self.receipt, self.get)
        self.add("identicons")
        self.downloads["identicons"] = b"corrupt"
        with self.assertRaises(ValueError):
            artifacts.publication_plan(self.receipt, self.get)
        with self.assertRaises(ValueError):
            artifacts.publication_plan(self.receipt, lambda *a, **k: None)

    def test_publish_selectors_fail_closed(self):
        self.assertIn("--workspace", artifacts.cargo_args("publish", artifacts.PACKAGES))
        self.assertIn("--no-verify", artifacts.cargo_args("publish", artifacts.PACKAGES))
        self.assertNotIn("--no-verify", artifacts.cargo_args("package", artifacts.PACKAGES))
        self.assertIn("--no-verify", artifacts.cargo_args("package", artifacts.PACKAGES, False))
        self.assertIn("identicons-cli", artifacts.cargo_args("publish", ("identicons-cli",)))
        for missing in ((), ("identicons",), ("unexpected",)):
            with self.assertRaises(ValueError):
                artifacts.cargo_args("publish", missing)

    def test_repackaging_mismatch_stops_before_upload(self):
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            for package in artifacts.PACKAGES:
                path = artifacts.package_path(package, self.version, root)
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(b"wrong")
            with patch.object(artifacts, "check_toolchain"), \
                    patch.object(artifacts, "command") as command:
                with self.assertRaises(ValueError):
                    artifacts.prepackage(self.receipt, artifacts.PACKAGES, root)
                self.assertEqual(command.call_count, 1)
                self.assertIn("package", command.call_args.args)
                self.assertNotIn("publish", command.call_args.args)

    def test_partial_publication_never_reuploads_library(self):
        self.add("identicons")

        def upload(*args, **kwargs):
            self.assertNotIn("--workspace", args)
            self.assertIn("identicons-cli", args)
            self.add("identicons-cli")

        with patch.object(artifacts, "publication_plan",
                          side_effect=lambda r: artifacts_plan(r, self.get)), \
                patch.object(artifacts, "check_toolchain"), \
                patch.object(artifacts, "compare_local"), \
                patch.object(artifacts, "command", side_effect=upload) as command:
            artifacts.publish(self.receipt)
            artifacts.publish(self.receipt)
            self.assertEqual(command.call_count, 1)


artifacts_plan = artifacts.publication_plan


class Recovery(unittest.TestCase):
    def setUp(self):
        self.run = dict(head_sha="commit", head_branch="v0.2.0",
                        event="workflow_dispatch", path=".github/workflows/publish.yml",
                        status="completed")
        self.jobs = [dict(name=name, conclusion="success") for name in resume.REQUIRED]
        self.artifacts = [dict(name="release-candidate", expired=False)]

    def check(self):
        resume.validate(self.run, self.jobs, self.artifacts, "commit", "v0.2.0")

    def test_exact_run(self):
        self.check()
        for field in ("head_sha", "head_branch", "event", "path", "status"):
            original = self.run[field]
            self.run[field] = "wrong"
            with self.subTest(field=field), self.assertRaises(ValueError):
                self.check()
            self.run[field] = original

    def test_recovery_uses_latest_execution_of_each_job(self):
        self.jobs[0]["run_attempt"] = 1
        self.jobs.append(dict(self.jobs[0], run_attempt=2, conclusion="failure"))
        with self.assertRaises(ValueError):
            self.check()
        self.jobs[-1]["conclusion"] = "success"
        self.check()
        self.jobs[0]["conclusion"] = "failure"
        self.check()

    def test_missing_failed_duplicate_and_expired(self):
        job = self.jobs.pop()
        with self.assertRaises(ValueError):
            self.check()
        self.jobs.append(job)
        job["conclusion"] = "failure"
        with self.assertRaises(ValueError):
            self.check()
        job["conclusion"] = "success"
        self.jobs.append(job.copy())
        with self.assertRaises(ValueError):
            self.check()
        self.jobs.pop()
        self.artifacts[0]["expired"] = True
        with self.assertRaises(ValueError):
            self.check()


class Finalization(unittest.TestCase):
    def test_attestation_propagation(self):
        message = f"no attestations for tag v0.2.0 (sha256:{'a' * 64})"
        pending = subprocess.CalledProcessError(1, ["gh"], stderr=message)
        with patch.object(finalize.time, "sleep") as sleep, patch.object(
            finalize.subprocess, "run", side_effect=[pending, subprocess.CompletedProcess([], 0)]
        ) as run:
            finalize.verify_release("v0.2.0", "example/identicons")
            sleep.assert_called_once_with(2)
            self.assertEqual(run.call_args_list[0], run.call_args_list[1])

        for error, attempts in (
            (pending, 6),
            (subprocess.CalledProcessError(1, ["gh"], stderr="invalid signature"), 1),
            (subprocess.CalledProcessError(1, ["gh"], stderr=message + "\ninvalid digest"), 1),
            (subprocess.CalledProcessError(1, ["gh"], stderr=message.replace("v0", "v1")), 1),
            (subprocess.CalledProcessError(4, ["gh"], stderr=message), 1),
        ):
            with self.subTest(error=error.stderr), patch.object(finalize.time, "sleep") as sleep, \
                    patch.object(finalize.subprocess, "run", side_effect=error) as run:
                with self.assertRaises(subprocess.CalledProcessError):
                    finalize.verify_release("v0.2.0", "example/identicons")
                self.assertEqual(run.call_count, attempts)
                self.assertEqual(sleep.call_count, attempts - 1)
                self.assertLessEqual(sum(call.args[0] for call in sleep.call_args_list), 60)

    def test_asset_upload_plan_and_mismatches(self):
        expected = {"a.crate": "a" * 64, "SHA256SUMS": "b" * 64}
        asset = dict(name="a.crate", state="uploaded", digest="sha256:" + "a" * 64)
        self.assertEqual(finalize.asset_plan([], expected), ("SHA256SUMS", "a.crate"))
        self.assertEqual(finalize.asset_plan([asset], expected), ("SHA256SUMS",))
        for invalid in ([asset, asset], [dict(asset, name="extra")],
                        [dict(asset, state="starter")], [dict(asset, digest="sha256:wrong")]):
            with self.assertRaises(ValueError):
                finalize.asset_plan(invalid, expected)

    def test_draft_finalization_is_idempotent(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            (folder / "a.crate").write_bytes(b"archive")
            (folder / "SHA256SUMS").write_bytes(b"checksums")
            receipt = dict(version="0.2.0-rc.1", commit="commit", qualification_run="123")
            state = []
            calls = []

            def api(path, method="GET", data=None, paginate=False):
                calls.append(method)
                if paginate:
                    return [state]
                if method == "POST":
                    state.append(dict(
                        id=1, tag_name=data["tag_name"], draft=True,
                        prerelease=data["prerelease"], immutable=False, assets=[],
                        html_url="https://github.com/example/identicons/releases/tag/v0.2.0-rc.1",
                    ))
                elif method == "PATCH":
                    self.assertEqual(len(state[0]["assets"]), 2)
                    self.assertEqual(data["make_latest"], "false")
                    state[0].update(draft=False, immutable=True)
                return state[0]

            def upload(*args, **kwargs):
                self.assertNotIn("--clobber", args)
                path = Path(args[3])
                state[0]["assets"].append(dict(
                    name=path.name, state="uploaded",
                    digest="sha256:" + artifacts.digest(path.read_bytes()),
                ))

            with patch.dict(os.environ, GITHUB_REPOSITORY="example/identicons"), \
                    patch.object(finalize, "load_evidence", return_value=receipt), \
                    patch.object(finalize, "release_notes", return_value="Notes\n"), \
                    patch.object(finalize, "publication_plan", return_value=()), \
                    patch.object(finalize, "api", side_effect=api), \
                    patch.object(finalize, "gh", side_effect=upload) as gh, \
                    patch.object(finalize.subprocess, "run", return_value=subprocess.CompletedProcess([], 0)) as verify:
                finalize.finalize(folder)
                finalize.finalize(folder)
                self.assertEqual(gh.call_count, 2)
                self.assertEqual(calls.count("POST"), 1)
                self.assertEqual(calls.count("PATCH"), 1)
                self.assertEqual(verify.call_count, 6)

    def test_refuse_mutable_or_wrong_release(self):
        release = dict(tag_name="v1.0.0", prerelease=False, draft=True, immutable=False)
        finalize.check_release(release, "v1.0.0", False)
        release["draft"] = False
        with self.assertRaises(ValueError):
            finalize.check_release(release, "v1.0.0", False)
        release["immutable"] = True
        finalize.check_release(release, "v1.0.0", False)
        with self.assertRaises(ValueError):
            finalize.check_release(release, "v1.0.0", True)
        with self.assertRaises(ValueError):
            finalize.find_release([release, release], "v1.0.0")


if __name__ == "__main__":
    unittest.main(verbosity=2)

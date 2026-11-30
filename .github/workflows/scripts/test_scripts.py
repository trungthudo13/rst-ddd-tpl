from contextlib import redirect_stderr, redirect_stdout
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch
from urllib.error import HTTPError, URLError

import prepare_release
import private_package
import report_image


class ReleaseTests(unittest.TestCase):
    def test_example_publishes_the_original_version_name(self):
        self.assertEqual(
            prepare_release.release_metadata("Owner/AuthzSrv", "v1.10.1"),
            {"image": "ghcr.io/owner/authzsrv", "tag": "v1.10.1", "version": "1.10.1"},
        )

    def test_valid_semver_versions_and_prereleases(self):
        for version in [
            "0.0.0", "1.10.1", "999999999999999999999.2.3", "1.0.0-alpha",
            "1.0.0-alpha.1", "1.0.0-0.3.7", "1.0.0-x.7.z.92",
            "1.0.0-x-y-z.--", "1.2.3--", "1.2.3-01a", "1.2.3-0",
        ]:
            for prefix in ("", "v"):
                tag = prefix + version
                with self.subTest(tag=tag):
                    result = prepare_release.release_metadata("owner/repo", tag)
                    self.assertEqual(result["tag"], tag)
                    self.assertEqual(result["version"], version)

    def test_build_metadata_is_preserved_and_encoded_for_docker(self):
        for tag in [
            "v1.10.1+build.7", "1.0.0-alpha+001", "1.0.0+20130313144700",
            "v1.0.0-beta+exp.sha.5114f85", "1.0.0+21AF26D3----117B344092BD",
        ]:
            with self.subTest(tag=tag):
                result = prepare_release.release_metadata("owner/repo", tag)
                self.assertEqual(result["tag"], tag.replace("+", "_"))
                self.assertEqual(result["version"], tag.removeprefix("v"))
                self.assertRegex(result["tag"], r"^[A-Za-z0-9_][A-Za-z0-9_.-]{0,127}$")

    def test_invalid_semver_and_injection_inputs_are_rejected(self):
        for tag in [
            "", "latest", "v1", "v1.2", "v1.2.3.4", "v01.2.3", "v1.02.3",
            "v1.2.03", "v1.2.3-01", "v1.2.3-alpha.01", "v1.2.3-",
            "v1.2.3-.alpha", "v1.2.3-alpha..1", "v1.2.3+", "v1.2.3+build..2",
            "v1.2.3_alpha", "vv1.2.3", "V1.2.3", "release-v1.2.3", "v١.2.3",
            "v1.2.3\n", " v1.2.3", "v1.2.3$(id)", "v1.2.3/../other",
        ]:
            with self.subTest(tag=tag):
                with self.assertRaises(ValueError):
                    prepare_release.release_metadata("owner/repo", tag)

    def test_docker_length_boundary_does_not_truncate(self):
        tag = "v1.2.3-" + "a" * 113
        self.assertEqual(len(f"builder-{tag}"), 128)
        self.assertEqual(prepare_release.release_metadata("owner/repo", tag)["tag"], tag)
        with self.assertRaisesRegex(ValueError, "128-character"):
            prepare_release.release_metadata("owner/repo", tag + "a")

    def test_repository_output_cannot_contain_injected_lines(self):
        for repository in ("owner", "/repo", "owner/repo/other", "owner/repo\ntag=latest"):
            with self.subTest(repository=repository):
                with self.assertRaises(ValueError):
                    prepare_release.release_metadata(repository, "v1.10.1")

    def test_main_appends_validated_github_outputs(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "output"
            output.write_text("existing=value\n")
            environment = {
                "GITHUB_EVENT_NAME": "push", "GITHUB_REF_TYPE": "tag",
                "GITHUB_REF_NAME": "v1.10.1", "GITHUB_REPOSITORY": "Owner/AuthzSrv",
                "GITHUB_OUTPUT": str(output),
            }
            with patch.dict(os.environ, environment, clear=True), redirect_stdout(io.StringIO()):
                self.assertEqual(prepare_release.main(), 0)
            self.assertEqual(
                output.read_text(),
                "existing=value\nimage=ghcr.io/owner/authzsrv\ntag=v1.10.1\nversion=1.10.1\n",
            )

    def test_main_rejects_other_events_and_invalid_versions_without_outputs(self):
        for event, ref_type, tag in [
            ("push", "branch", "v1.10.1"), ("pull_request", "tag", "v1.10.1"),
            ("workflow_dispatch", "tag", "v1.10.1"), ("push", "tag", "v01.10.1"),
        ]:
            with self.subTest(event=event, ref_type=ref_type, tag=tag):
                with tempfile.TemporaryDirectory() as directory:
                    output = Path(directory) / "output"
                    environment = {
                        "GITHUB_EVENT_NAME": event, "GITHUB_REF_TYPE": ref_type,
                        "GITHUB_REF_NAME": tag, "GITHUB_REPOSITORY": "owner/repo",
                        "GITHUB_OUTPUT": str(output),
                    }
                    with patch.dict(os.environ, environment, clear=True), redirect_stderr(io.StringIO()):
                        self.assertEqual(prepare_release.main(), 1)
                    self.assertFalse(output.exists())


class PackageTests(unittest.TestCase):
    def test_private_package_for_organizations_and_users(self):
        for owner_type, scope in [("Organization", "orgs"), ("User", "users")]:
            with self.subTest(owner_type=owner_type):
                with patch.object(private_package, "read_api", side_effect=[
                    {"type": owner_type}, {"visibility": "private"},
                ]) as read, redirect_stdout(io.StringIO()):
                    private_package.require_private_package("Owner/Repo", "https://api.github.com", "test-token")
                self.assertEqual(read.call_args_list[0].args[0], "users/owner")
                self.assertEqual(read.call_args_list[1].args[0], f"{scope}/owner/packages/container/repo")

    def test_non_private_or_unspecified_visibility_is_rejected(self):
        for visibility in ["public", "internal", None]:
            with self.subTest(visibility=visibility):
                with patch.object(private_package, "read_api", side_effect=[
                    {"type": "Organization"}, {"visibility": visibility},
                ]):
                    with self.assertRaisesRegex(ValueError, "Private visibility"):
                        private_package.require_private_package("owner/repo", "https://api.github.com", "test-token")

    def test_missing_package_can_be_created_private(self):
        missing = HTTPError("https://api.github.com/package", 404, "Not found", {}, None)
        with patch.object(private_package, "read_api", side_effect=[{"type": "Organization"}, missing]):
            with redirect_stdout(io.StringIO()) as output:
                private_package.require_private_package("owner/repo", "https://api.github.com", "test-token")
        self.assertIn("defaults to private", output.getvalue())

    def test_owner_lookup_failure_is_not_treated_as_a_missing_package(self):
        missing = HTTPError("https://api.github.com/owner", 404, "Not found", {}, None)
        with patch.object(private_package, "read_api", side_effect=missing):
            with self.assertRaises(HTTPError):
                private_package.require_private_package("owner/repo", "https://api.github.com", "test-token")

    def test_permission_and_server_failures_stop_publication(self):
        for status in [401, 403, 422, 429, 500, 503]:
            with self.subTest(status=status):
                error = HTTPError("https://api.github.com/package", status, "Failure", {}, None)
                with patch.object(private_package, "read_api", side_effect=[{"type": "Organization"}, error]):
                    with self.assertRaises(HTTPError):
                        private_package.require_private_package("owner/repo", "https://api.github.com", "test-token")

    def test_unsupported_owner_is_rejected(self):
        with patch.object(private_package, "read_api", return_value={"type": "Bot"}):
            with self.assertRaisesRegex(ValueError, "Unsupported"):
                private_package.require_private_package("owner/repo", "https://api.github.com", "test-token")

    def test_api_authentication_is_sent_in_headers(self):
        with patch.object(private_package, "urlopen", return_value=io.BytesIO(b'{"type":"Organization"}')) as request:
            self.assertEqual(private_package.read_api("users/owner", "https://api.github.com", "test-token"), {"type": "Organization"})
        call = request.call_args
        self.assertEqual(call.args[0].get_header("Authorization"), "Bearer test-token")
        self.assertNotIn("test-token", call.args[0].full_url)
        self.assertEqual(call.kwargs["timeout"], 30)

    def test_main_returns_failure_without_printing_the_token(self):
        for error in [
            HTTPError("https://api.github.com/owner", 403, "Forbidden", {}, None),
            URLError("unavailable"), ValueError("Private visibility required"),
        ]:
            with self.subTest(error=type(error).__name__):
                environment = {
                    "GITHUB_REPOSITORY": "owner/repo", "GITHUB_API_URL": "https://api.github.com",
                    "GH_TOKEN": "test-token",
                }
                with patch.dict(os.environ, environment, clear=True), patch.object(
                    private_package, "read_api", side_effect=error,
                ), redirect_stderr(io.StringIO()) as stderr:
                    self.assertEqual(private_package.main(), 1)
                self.assertNotIn("test-token", stderr.getvalue())


class SummaryTests(unittest.TestCase):
    def test_each_target_summary_preserves_content_and_reports_its_own_tags(self):
        for target, prefix in [("runtime", ""), ("builder", "builder-")]:
            with self.subTest(target=target), tempfile.TemporaryDirectory() as directory:
                destination = Path(directory) / "summary"
                destination.write_text("Existing summary\n")
                digest = "sha256:" + "a" * 64
                report_image.write_summary(
                    "ghcr.io/owner/repo", target, f"{prefix}v1.10.1", f"{prefix}latest",
                    digest, destination,
                )
                result = destination.read_text()
                self.assertTrue(result.startswith("Existing summary\n"))
                self.assertIn(f"### Published {target} image", result)
                tags = result.split("```text\n")[1].split("```")[0].splitlines()
                self.assertEqual(tags, [
                    f"ghcr.io/owner/repo:{prefix}latest", f"ghcr.io/owner/repo:{prefix}v1.10.1",
                ])
                self.assertIn(f"docker pull ghcr.io/owner/repo@{digest}", result)


class ManifestTests(unittest.TestCase):
    def publish(self, digests=("a" * 64, "b" * 64), **overrides):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            digest_dir = root / "digests"
            if digests is not None:
                digest_dir.mkdir()
                for digest in digests:
                    (digest_dir / digest).touch()
            docker = root / "docker"
            docker.write_text(
                '#!/usr/bin/env python3\nimport json, os, sys\n'
                'with open(os.environ["DOCKER_LOG"], "a") as log:\n'
                '    log.write(json.dumps(sys.argv[1:]) + "\\n")\n'
                'if sys.argv[3] == os.environ.get("FAIL_OPERATION"):\n'
                '    sys.exit(23)\n'
                'if sys.argv[3] == "inspect":\n'
                '    print(os.environ["INSPECT_DIGEST"])\n'
            )
            docker.chmod(0o755)
            log = root / "commands"
            output = root / "output"
            output.write_text("existing=value\n")
            environment = dict(
                os.environ, PATH=f"{root}:{os.environ['PATH']}", DOCKER_LOG=str(log),
                DIGESTS_DIR=str(digest_dir), IMAGE_NAME="ghcr.io/owner/repo",
                IMAGE_TAG="v1.10.1", LATEST_TAG="latest", GITHUB_OUTPUT=str(output),
                INSPECT_DIGEST="sha256:" + "c" * 64,
            )
            environment.update(overrides)
            script = Path(__file__).resolve().parent / "publish_manifest.sh"
            result = subprocess.run(["bash", str(script)], env=environment, capture_output=True, text=True)
            calls = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
            return result, calls, output.read_text()

    def test_each_target_publishes_both_architectures_and_reports_the_exact_digest(self):
        for prefix in ("", "builder-"):
            with self.subTest(prefix=prefix):
                result, calls, output = self.publish(IMAGE_TAG=f"{prefix}v1.10.1", LATEST_TAG=f"{prefix}latest")
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertEqual(calls, [
                    ["buildx", "imagetools", "create", "--tag", f"ghcr.io/owner/repo:{prefix}latest",
                     "--tag", f"ghcr.io/owner/repo:{prefix}v1.10.1",
                     "ghcr.io/owner/repo@sha256:" + "a" * 64, "ghcr.io/owner/repo@sha256:" + "b" * 64],
                    ["buildx", "imagetools", "inspect", f"ghcr.io/owner/repo:{prefix}v1.10.1",
                     "--format", "{{.Manifest.Digest}}"],
                ])
                self.assertEqual(output, "existing=value\ndigest=sha256:" + "c" * 64 + "\n")

    def test_missing_incomplete_extra_or_malformed_digests_stop_before_docker(self):
        for digests in [
            None, (), ("a" * 64,), ("a" * 64, "b" * 64, "c" * 64),
            ("a" * 64, "invalid"), ("a" * 64, ".hidden"), ("a" * 64, "B" * 64),
        ]:
            with self.subTest(digests=digests):
                result, calls, output = self.publish(digests)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("::error::", result.stderr)
                self.assertEqual(calls, [])
                self.assertEqual(output, "existing=value\n")

    def test_create_and_inspect_failures_preserve_outputs_and_stop(self):
        for operation, call_count in [("create", 1), ("inspect", 2)]:
            with self.subTest(operation=operation):
                result, calls, output = self.publish(FAIL_OPERATION=operation)
                self.assertEqual(result.returncode, 23)
                self.assertEqual(len(calls), call_count)
                self.assertEqual(calls[-1][2], operation)
                self.assertEqual(output, "existing=value\n")

    def test_invalid_registry_digest_is_not_reported_as_success(self):
        for digest in ["", "invalid", "sha256:" + "c" * 63, "sha256:" + "c" * 64 + "\nother=value"]:
            with self.subTest(digest=digest):
                result, calls, output = self.publish(INSPECT_DIGEST=digest)
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("invalid manifest digest", result.stderr)
                self.assertEqual(len(calls), 2)
                self.assertEqual(output, "existing=value\n")


if __name__ == "__main__":
    unittest.main()

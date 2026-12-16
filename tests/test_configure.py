"""Test configuration through its command-line interface, without requiring Cargo."""

import contextlib
import copy
import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import textwrap
import tomllib
import unittest
from pathlib import Path
from unittest.mock import patch
from urllib.error import URLError

TEMPLATE = Path(__file__).resolve().parents[1]


class ConfigureTest(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name) / "sample-rust"
        shutil.copytree(
            TEMPLATE,
            self.root,
            ignore=shutil.ignore_patterns("target", "__pycache__", ".git", ".amp"),
        )

    def configure(self, *arguments, answers=None, github=False):
        return subprocess.run(
            [
                sys.executable,
                str(self.root / "configure.py"),
                "--no-check",
                *([] if github else ["--no-github"]),
                *arguments,
            ],
            cwd=self.directory.name,
            input=answers,
            capture_output=True,
            text=True,
            encoding="utf-8",
            env={**os.environ, "PYTHONIOENCODING": "utf-8"},
            check=False,
        )

    def snapshot(self):
        return {
            str(path.relative_to(self.root)): path.read_bytes()
            for path in self.root.rglob("*")
            if path.is_file()
        }

    def test_default_configuration_attempts_github_and_prints_remaining_steps(self):
        result = self.configure("--defaults", github=True)
        self.assertEqual(result.returncode, 1)
        self.assertIn("GitHub setup incomplete:", result.stderr)
        self.assertIn("scripts/setup-github.py again", result.stdout)
        self.assertIn(
            "https://crates.io/crates/spatie-laravel-skeleton/settings", result.stdout
        )
        self.assertIn("workflow: release.yml; environment: release", result.stdout)
        self.assertTrue((self.root / "scripts/setup-github.py").exists())
        self.assertTrue((self.root / ".github/workflows/release.yml").exists())

    def test_generated_github_setup_creates_verifies_and_preserves_protections(self):
        result = self.configure("--defaults")
        self.assertEqual(result.returncode, 0, result.stderr)
        spec = importlib.util.spec_from_file_location(
            "setup_github", self.root / "scripts/setup-github.py"
        )
        setup = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(setup)
        valid = {
            "can_admins_bypass": False,
            "deployment_branch_policy": {
                "protected_branches": False,
                "custom_branch_policies": True,
            },
            "protection_rules": [],
        }
        policy = {"total_count": 1, "branch_policies": [{"name": "v*", "type": "tag"}]}
        tags = {
            "id": 123,
            "name": "Release tags: maintainers and admins",
            "target": "tag",
            "enforcement": "active",
            "bypass_actors": [
                {
                    "actor_id": 2,
                    "actor_type": "RepositoryRole",
                    "bypass_mode": "always",
                },
                {
                    "actor_id": 5,
                    "actor_type": "RepositoryRole",
                    "bypass_mode": "always",
                },
            ],
            "conditions": {"ref_name": {"include": ["refs/tags/v*"], "exclude": []}},
            "rules": [{"type": "creation"}, {"type": "update"}, {"type": "deletion"}],
        }
        cases = (
            "missing",
            "existing",
            "bypass",
            "reviewer",
            "extra-policy",
            "branch-policy",
            "refused",
            "wrong-origin",
            "tags-disabled",
            "tags-writer",
            "tags-missing-update",
            "tags-exclusion",
            "tags-refused",
        )
        for case in cases:
            with self.subTest(case=case):
                state = {
                    "repo": {
                        "full_name": setup.REPOSITORY,
                        "has_discussions": False,
                        "has_projects": True,
                        "has_wiki": True,
                    },
                    "environment": None
                    if case in {"missing", "refused"}
                    else copy.deepcopy(valid),
                    "policies": copy.deepcopy(policy),
                    "tags": None
                    if case in {"missing", "tags-refused"}
                    else copy.deepcopy(tags),
                }
                if case == "bypass":
                    state["environment"]["can_admins_bypass"] = True
                if case == "reviewer":
                    state["environment"]["protection_rules"] = [
                        {
                            "type": "required_reviewers",
                            "reviewers": [{"type": "User", "reviewer": {"id": 483853}}],
                        }
                    ]
                if case == "extra-policy":
                    state["policies"]["total_count"] = 2
                if case == "branch-policy":
                    state["policies"]["branch_policies"][0]["type"] = "branch"
                if case == "tags-disabled":
                    state["tags"]["enforcement"] = "disabled"
                if case == "tags-writer":
                    state["tags"]["bypass_actors"][0]["actor_id"] = 4
                if case == "tags-missing-update":
                    state["tags"]["rules"].pop(1)
                if case == "tags-exclusion":
                    state["tags"]["conditions"]["ref_name"]["exclude"] = [
                        "refs/tags/v1*"
                    ]
                original = copy.deepcopy(state)

                def run(command, **kwargs):
                    status, data, error = 0, None, ""
                    if command[0] == "git":
                        remote = (
                            "git@github.com:"
                            + (
                                "spatie/wrong"
                                if case == "wrong-origin"
                                else setup.REPOSITORY
                            )
                            + ".git"
                        )
                        return subprocess.CompletedProcess(command, 0, remote, "")
                    method, path = command[3:5]
                    body = json.loads(kwargs["input"]) if kwargs.get("input") else None
                    if "/rulesets" in path:
                        if method == "POST":
                            if case == "tags-refused":
                                status, error = (
                                    1,
                                    "gh: Resource not accessible (HTTP 403)",
                                )
                            else:
                                state["tags"] = {"id": 123, **body}
                        data = (
                            ([state["tags"]] if state["tags"] else [])
                            if "?" in path
                            else state["tags"]
                        )
                    elif path.endswith("/deployment-branch-policies"):
                        if method == "POST":
                            state["policies"] = {
                                "total_count": 1,
                                "branch_policies": [body],
                            }
                        data = state["policies"]
                    elif path.endswith("/environments/release"):
                        if method == "PUT":
                            if case == "refused":
                                status, error = (
                                    1,
                                    "gh: Resource not accessible (HTTP 403)",
                                )
                            else:
                                state["environment"] = {
                                    **body,
                                    "protection_rules": [
                                        {
                                            "type": "required_reviewers",
                                            "reviewers": [
                                                {
                                                    "type": r["type"],
                                                    "reviewer": {"id": r["id"]},
                                                }
                                                for r in body["reviewers"]
                                            ],
                                        }
                                    ]
                                    if body["reviewers"]
                                    else [],
                                }
                        data = state["environment"]
                        if data is None and not status:
                            status, error = 1, "gh: Not Found (HTTP 404)"
                    else:
                        if method == "PATCH":
                            state["repo"].update(body)
                        data = state["repo"]
                    return subprocess.CompletedProcess(
                        command, status, json.dumps(data), error
                    )

                with (
                    patch.object(setup.shutil, "which", return_value="gh"),
                    patch.object(setup.subprocess, "run", side_effect=run),
                    contextlib.redirect_stdout(io.StringIO()) as output,
                    contextlib.redirect_stderr(io.StringIO()) as error,
                ):
                    status = setup.main()
                    if case in {"missing", "existing"}:
                        self.assertEqual(status, 0, error.getvalue())
                        self.assertEqual(
                            state["environment"]["can_admins_bypass"], False
                        )
                        self.assertEqual(
                            state["environment"]["deployment_branch_policy"],
                            valid["deployment_branch_policy"],
                        )
                        self.assertEqual(
                            state["environment"]["protection_rules"],
                            valid["protection_rules"],
                        )
                        self.assertEqual(state["policies"], policy)
                        self.assertEqual(state["tags"], tags)
                        self.assertEqual(
                            state["repo"],
                            {
                                "full_name": setup.REPOSITORY,
                                "has_discussions": True,
                                "has_projects": False,
                                "has_wiki": False,
                            },
                        )
                        configured = copy.deepcopy(state)
                        self.assertEqual(setup.main(), 0)
                        self.assertEqual(state, configured)
                    else:
                        self.assertEqual(status, 1)
                        self.assertEqual(state["environment"], original["environment"])
                        self.assertEqual(state["policies"], original["policies"])
                        self.assertEqual(state["tags"], original["tags"])
                    self.assertIn(
                        f"https://crates.io/crates/{setup.CRATE}/settings",
                        output.getvalue(),
                    )
                    self.assertIn(
                        "workflow: release.yml; environment: release", output.getvalue()
                    )
                    if case == "wrong-origin":
                        self.assertEqual(state, original)
                    if case in {"refused", "tags-refused"}:
                        self.assertIn("HTTP 403", error.getvalue())

    def test_configures_metadata_imports_docs_and_cleanup(self):
        expected_headings = [
            "Support us",
            "Installation",
            "Usage",
            "Testing",
            "Changelog",
            "Contributing",
            "Security Vulnerabilities",
            "Credits",
            "License",
        ]
        template_readme = (self.root / "README.md").read_text(encoding="utf-8")
        self.assertEqual(
            re.findall(r"^## (.+)$", template_readme, re.MULTILINE),
            expected_headings,
        )
        template_dependabot = (self.root / ".github/dependabot.yml").read_text()
        self.assertNotRegex(template_dependabot, r"(?m)^  - package-ecosystem: cargo$")
        description = 'Work with "images" at C:\\photos: café'
        author = 'Zoë "Example"'
        result = self.configure(
            "--defaults",
            "--package-name",
            "photo-tools",
            "--owner",
            "example-org",
            "--author-name",
            author,
            "--author-email",
            "zoe@example.org",
            "--author-username",
            "zoe-example",
            "--description",
            description,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        cargo = tomllib.loads((self.root / "Cargo.toml").read_text(encoding="utf-8"))
        manifest = cargo["package"]
        self.assertEqual(manifest["name"], "spatie-laravel-photo-tools")
        self.assertEqual(cargo["lib"]["name"], "spatie_photo_tools")
        self.assertFalse(manifest["publish"])
        self.assertEqual(manifest["authors"], [f"{author} <zoe@example.org>"])
        self.assertEqual(manifest["description"], description)
        self.assertEqual(
            manifest["repository"],
            "https://github.com/example-org/laravel-photo-tools-rust",
        )
        self.assertEqual(manifest["edition"], "2024")
        self.assertEqual(manifest["rust-version"], "1.99")
        self.assertEqual(cargo["dependencies"]["laravel"]["version"], ">=0.1.0, <1.0")
        self.assertEqual(cargo["dependencies"]["spatie-laravel-package-tools"], ">=0.1.5, <1.0")
        self.assertIn(
            "use spatie_photo_tools::{Config, Service, service_provider}",
            (self.root / "tests/provider.rs").read_text(),
        )
        self.assertIn("title: v1\n", (self.root / "docs/_index.md").read_text())
        self.assertIn(
            "github: example-org", (self.root / ".github/FUNDING.yml").read_text()
        )
        self.assertIn(
            "${{ matrix.os }}", (self.root / ".github/workflows/ci.yml").read_text()
        )
        release = (self.root / ".github/workflows/release.yml").read_text()
        self.assertIn("CRATE_NAME: 'spatie-laravel-photo-tools'", release)
        self.assertIn("${{ steps.auth.outputs.token }}", release)
        self.assertFalse((self.root / ".github/workflows/release.yml.stub").exists())
        self.assertFalse((TEMPLATE / ".github/workflows/release.yml").exists())
        self.assertIn(
            "repository owner `example-org`, repository name `laravel-photo-tools-rust`",
            (self.root / "docs/releasing.md").read_text(),
        )
        dependabot = (self.root / ".github/dependabot.yml").read_text()
        self.assertRegex(dependabot, r"(?m)^  - package-ecosystem: cargo$")
        self.assertNotIn("# after-configure ", dependabot)
        for name in ("configure.py", "SKELETON.md", "tests/test_configure.py"):
            self.assertFalse((self.root / name).exists(), name)
        readme = (self.root / "README.md").read_text(encoding="utf-8")
        self.assertNotIn("<!--delete-->", readme)
        self.assertNotIn("<!--/delete-->", readme)
        self.assertNotIn("python3 configure.py", readme)
        self.assertIn(
            "https://github.com/apollographql/skills/tree/main/skills/rust-best-practices",
            readme,
        )
        self.assertNotIn("img.shields.io", readme)
        self.assertIn(
            "https://crates.io/crates/spatie-laravel-photo-tools/settings", readme
        )
        self.assertNotIn("SPATIE_GITHUB_TOKEN", readme)
        self.assertIn("No GitHub token is needed", readme)
        self.assertIn(
            'Package::new("photo-tools")', (self.root / "src/lib.rs").read_text()
        )
        self.assertIn(
            '#[env("PHOTO_TOOLS_ENABLED", default = true)]',
            (self.root / "src/lib.rs").read_text(),
        )
        self.assertIn(
            '.with_env("PHOTO_TOOLS_ENABLED", "false")',
            (self.root / "tests/provider.rs").read_text(),
        )
        self.assertEqual(
            re.findall(r"^## (.+)$", readme, re.MULTILINE),
            expected_headings,
        )
        self.assertTrue(
            readme.startswith(f"# {description}\n\nRegistry publication is disabled")
        )
        self.assertLess(readme.rindex(description), readme.index("## Support us"))
        for name, value in self.snapshot().items():
            self.assertNotRegex(value, rb"\{\{[a-z_]+\}\}", name)

    def test_framework_guard_rejects_duplicate_or_wrong_framework_versions(self):
        workflow = (self.root / ".github/workflows/laravel-compatibility.yml").read_text()
        guard = textwrap.dedent(
            workflow.split("<<'PY'\n", 1)[1].split("          PY\n", 1)[0]
        )
        metadata = self.root / "metadata.json"
        for versions, succeeds in [
            (["0.3.0"], True),
            (["0.1.0", "0.3.0"], False),
            (["0.2.0"], False),
            ([], False),
        ]:
            with self.subTest(versions=versions):
                metadata.write_text(
                    json.dumps({
                        "packages": [
                            {"name": "laravel-rust", "version": version}
                            for version in versions
                        ] + [{"name": "other-package", "version": "1.0.0"}]
                    })
                )
                result = subprocess.run(
                    [sys.executable, "-c", guard, str(metadata), "0.3.0"],
                    capture_output=True,
                    text=True,
                    check=False,
                )
                self.assertEqual(result.returncode == 0, succeeds, result.stderr)

    def test_generated_release_guard_accepts_only_next_stable_patch_on_main(self):
        result = self.configure("--defaults")
        self.assertEqual(result.returncode, 0, result.stderr)
        workflow = (self.root / ".github/workflows/release.yml").read_text()
        guard = textwrap.dedent(
            workflow.split("python3 - <<'PY'\n", 1)[1].split("          PY\n", 1)[0]
        )
        manifest_path = self.root / "Cargo.toml"
        manifest = manifest_path.read_text().replace("publish = false\n", "")
        crate_name = tomllib.loads(manifest)["package"]["name"]

        def git(*arguments):
            return subprocess.run(
                ["git", *arguments], cwd=self.root, check=True, capture_output=True
            )

        git("init", "-b", "main")
        git(
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "--allow-empty",
            "-m",
            "Main",
        )
        git("remote", "add", "origin", str(self.root))
        git("checkout", "-b", "side")
        git(
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "--allow-empty",
            "-m",
            "Off main",
        )
        git("checkout", "main")
        environment = {
            "CRATE_NAME": crate_name,
            "GITHUB_EVENT_NAME": "push",
            "GITHUB_REF_TYPE": "tag",
            "GITHUB_REF_NAME": "v1.4.10",
            "GITHUB_REPOSITORY": "example-org/example-rust",
        }
        versions = [{"num": num} for num in ("1.4.8", "2.0.0-rc.1", "1.4.9", "1.3.99")]

        def validate(
            version="1.4.10",
            *,
            overrides=None,
            registry=None,
            error=None,
            disabled=False,
        ):
            manifest_path.write_text(
                manifest.replace('version = "0.1.0"', f'version = "{version}"')
            )
            if disabled:
                manifest_path.write_text(
                    manifest_path.read_text().replace(
                        "[package]\n", "[package]\npublish = false\n"
                    )
                )
            response = io.BytesIO(
                json.dumps(
                    {"versions": versions if registry is None else registry}
                ).encode()
            )
            with (
                contextlib.chdir(self.root),
                patch.dict(os.environ, {**environment, **(overrides or {})}),
                patch(
                    "urllib.request.urlopen", return_value=response, side_effect=error
                ),
                contextlib.redirect_stdout(io.StringIO()) as output,
            ):
                exec(compile(guard, "release.yml", "exec"), {})
            return output.getvalue()

        self.assertIn(f"Validated {crate_name} 1.4.10 on main", validate())
        for version in (
            "1.4.9",
            "1.4.11",
            "1.5.0",
            "2.0.0",
            "1.4.10-rc.1",
            "1.4.10+build",
            "01.4.10",
        ):
            with self.subTest(version=version), self.assertRaises(SystemExit):
                validate(version, overrides={"GITHUB_REF_NAME": f"v{version}"})
        for overrides in (
            {"GITHUB_EVENT_NAME": "workflow_dispatch"},
            {"GITHUB_REF_TYPE": "branch"},
            {"GITHUB_REF_NAME": "1.4.10"},
            {"GITHUB_REF_NAME": "v1.4.11"},
            {"CRATE_NAME": "another-crate"},
        ):
            with self.subTest(overrides=overrides), self.assertRaises(SystemExit):
                validate(overrides=overrides)
        for registry in (
            [],
            [{"num": "2.0.0-rc.1"}],
            [{"num": "1.4.10", "yanked": True}],
        ):
            with self.subTest(registry=registry), self.assertRaises(SystemExit):
                validate(registry=registry)
        with self.assertRaisesRegex(SystemExit, "publication is disabled"):
            validate(disabled=True)
        with self.assertRaises(URLError):
            validate(error=URLError("registry unavailable"))
        git("checkout", "side")
        with self.assertRaises(subprocess.CalledProcessError):
            validate()

    def test_configures_longest_package_name(self):
        result = self.configure("--defaults", "--package-name", "a" * 49)
        self.assertEqual(result.returncode, 0, result.stderr)
        manifest = tomllib.loads((self.root / "Cargo.toml").read_text())
        self.assertEqual(manifest["package"]["name"], "spatie-laravel-" + "a" * 49)
        self.assertEqual(manifest["lib"]["name"], "spatie_" + "a" * 49)

    def test_interactive_configuration_reprompts_and_confirms(self):
        result = self.configure(
            answers="Invalid Name\ninteractive\nspatie\nFreek\nfreek@example.org\nfreekmurze\nAn interactive package\ny\n"
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("Use a lowercase package name", result.stdout)
        self.assertIn(
            'name = "spatie-laravel-interactive"',
            (self.root / "Cargo.toml").read_text(),
        )

    def test_declining_and_eof_leave_files_unchanged(self):
        before = self.snapshot()
        for answers in ("\n" * 6 + "n\n", ""):
            with self.subTest(answers=answers):
                result = self.configure(answers=answers)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual(self.snapshot(), before)

    def test_invalid_names_and_multiline_metadata_leave_files_unchanged(self):
        before = self.snapshot()
        for flag, value in (
            ("--package-name", "two--words"),
            ("--package-name", "123-crate"),
            ("--package-name", "Uppercase"),
            ("--package-name", "a" * 50),
            ("--package-name", "../escape"),
            ("--package-name", "laravel-tags"),
            ("--package-name", "spatie-tags"),
            ("--package-name", "tags-rust"),
            ("--package-name", "photo_tools"),
            ("--owner", "not/owner"),
            ("--description", "line one\nline two"),
            ("--description", "{{crate_name}}"),
        ):
            with self.subTest(flag=flag, value=value):
                result = self.configure("--defaults", flag, value)
                self.assertNotEqual(result.returncode, 0, result.stdout)
                self.assertEqual(self.snapshot(), before)

    def test_unknown_placeholder_fails_before_any_writes(self):
        (self.root / "unexpected.md").write_text("{{unknown_placeholder}}")
        before = self.snapshot()
        result = self.configure("--defaults")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.snapshot(), before)

    def test_does_not_change_git_build_files_or_binary_assets(self):
        for name in (".git/config", ".amp/cache", "target/cache", "asset.bin"):
            path = self.root / name
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(
                b"\xff{{crate_name}}" if name.endswith("bin") else b"{{crate_name}}"
            )
        before = {
            name: (self.root / name).read_bytes()
            for name in (".git/config", ".amp/cache", "target/cache", "asset.bin")
        }
        result = self.configure("--defaults")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(
            {name: (self.root / name).read_bytes() for name in before}, before
        )


if __name__ == "__main__":
    unittest.main()

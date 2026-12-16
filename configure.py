#!/usr/bin/env python3
"""Configure a Spatie Laravel Rust package with Python 3.11+."""

import argparse
import datetime
import json
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent
TOKEN = re.compile(r"\{\{([a-z_]+)\}\}")
SKIP = {".git", ".amp", "target", "__pycache__", ".venv"}
REMOVE = ("configure.py", "tests/test_configure.py", "SKELETON.md")


def git_config(key):
    if not shutil.which("git"):
        return ""
    result = subprocess.run(
        ["git", "config", "--get", key],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    return result.stdout.strip() if result.returncode == 0 else ""


def text(value):
    return (
        bool(value.strip())
        and not any(ord(char) < 32 or ord(char) == 127 for char in value)
        and "{{" not in value
        and "}}" not in value
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--defaults", action="store_true", help="Accept defaults without prompting"
    )
    parser.add_argument(
        "--no-check",
        action="store_true",
        help="Skip running Cargo checks after configuration",
    )
    parser.add_argument(
        "--no-github",
        action="store_true",
        help="Skip GitHub repository setup (offline/CI)",
    )
    fields = [
        (
            "package_name",
            "Package name (without laravel-, spatie-, or -rust)",
            "skeleton",
            lambda value: (
                re.fullmatch(r"[a-z][a-z0-9]*(?:-[a-z0-9]+)*", value) is not None
                and len("spatie-laravel-" + value) <= 64
                and not value.startswith(("laravel-", "spatie-"))
                and not value.endswith("-rust")
            ),
            "Use a lowercase package name such as photo-tools, without naming prefixes or -rust (maximum 49 characters).",
        ),
        (
            "owner",
            "GitHub owner",
            "spatie",
            lambda value: (
                re.fullmatch(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?", value)
                is not None
                and "--" not in value
            ),
            "Use a GitHub user or organization name.",
        ),
        (
            "author_name",
            "Author name",
            git_config("user.name") or "Spatie",
            text,
            "Enter a nonempty single-line name.",
        ),
        (
            "author_email",
            "Author email",
            git_config("user.email") or "info@spatie.be",
            lambda value: (
                text(value)
                and re.fullmatch(r"[^\s<>@]+@[^\s<>@]+\.[^\s<>@]+", value) is not None
            ),
            "Enter an email address.",
        ),
        (
            "author_username",
            "Author GitHub username",
            "freekmurze",
            lambda value: (
                re.fullmatch(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?", value)
                is not None
                and "--" not in value
            ),
            "Use a GitHub username.",
        ),
        (
            "description",
            "Package description / README title (use the PHP package's description for a port)",
            "A Laravel package by Spatie",
            text,
            "Enter a nonempty single-line description.",
        ),
    ]
    for name, label, default, validator, hint in fields:
        parser.add_argument(
            "--" + name.replace("_", "-"), help=f"{label} (default: {default})"
        )
    args = parser.parse_args()
    values = {}
    for name, label, default, validator, hint in fields:
        value = getattr(args, name)
        if value is not None or args.defaults:
            value = default if value is None else value
            if not validator(value):
                parser.error(f"{label}: {hint}")
        else:
            while True:
                value = input(f"{label} [{default}]: ").strip() or default
                if validator(value):
                    break
                print(hint)
        values[name] = value

    print("\nConfigure this package:")
    for name, value in values.items():
        print(f"  {name.replace('_', ' ')}: {value}")
    if not args.defaults and input(
        "Modify template files? [y/N]: "
    ).strip().lower() not in {"y", "yes"}:
        print("Cancelled. No files changed.")
        return 1

    values["crate_name"] = "spatie-laravel-" + values["package_name"]
    values["repository"] = "laravel-" + values["package_name"] + "-rust"
    values["crate_import"] = "spatie_" + values["package_name"].replace("-", "_")
    values["env_prefix"] = values["package_name"].upper().replace("-", "_")
    values["year"] = str(datetime.date.today().year)
    values["author"] = f"{values['author_name']} <{values['author_email']}>"
    for name, value in list(values.items()):
        values[name + "_quoted"] = json.dumps(value, ensure_ascii=False)

    # Render and validate everything before changing any file.
    changes = {}
    for path in sorted(ROOT.rglob("*")):
        relative = path.relative_to(ROOT)
        if (
            any(part in SKIP for part in relative.parts)
            or str(relative).replace("\\", "/") in REMOVE
            or path.is_dir()
        ):
            continue
        if path.is_symlink():
            raise ValueError(f"Refusing to configure a symlink: {relative}")
        try:
            original = path.read_text(encoding="utf-8")
        except UnicodeDecodeError:
            continue
        rendered = TOKEN.sub(lambda match: values[match[1]], original)
        if relative.as_posix() == ".github/dependabot.yml":
            rendered = rendered.replace("# after-configure ", "")
        rendered = re.sub(
            r"<!--delete-->.*?<!--/delete-->\n?",
            "",
            rendered,
            flags=re.DOTALL,
        )
        if rendered != original:
            changes[path] = rendered
    tomllib.loads(changes.get(ROOT / "Cargo.toml", (ROOT / "Cargo.toml").read_text()))
    for path, rendered in changes.items():
        path.write_text(rendered, encoding="utf-8", newline="\n")
    (ROOT / ".github/workflows/release.yml.stub").rename(
        ROOT / ".github/workflows/release.yml"
    )
    for name in REMOVE:
        (ROOT / name).unlink(missing_ok=True)

    print(
        "\nConfigured. The configure script and template-only files have been removed."
    )
    print(
        "Registry publication remains disabled. Review the sample provider and configuration."
    )
    github_status = 0
    if args.no_github:
        print(
            "GitHub setup skipped. Run python3 scripts/setup-github.py when ready; see README.md for remaining release steps."
        )
    else:
        github_status = subprocess.run(
            [sys.executable, str(ROOT / "scripts/setup-github.py")], cwd=ROOT
        ).returncode
    if args.no_check:
        print(
            "Checks skipped. Run cargo generate-lockfile, then the commands in docs/testing.md."
        )
        return github_status
    commands = [
        ["cargo", "generate-lockfile"],
        ["cargo", "fmt", "--all", "--", "--check"],
        [
            "cargo",
            "clippy",
            "--locked",
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ],
        ["cargo", "test", "--locked", "--all-targets", "--all-features"],
        ["cargo", "test", "--locked", "--doc", "--all-features"],
    ]
    for command in commands:
        print("+ " + " ".join(command), flush=True)
        subprocess.run(command, cwd=ROOT, check=True)
    print(
        "Cargo checks passed. CI also checks rustdoc, MSRV, packaging and security advisories."
    )
    return github_status


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (EOFError, KeyboardInterrupt):
        sys.exit("Cancelled.")
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(f"Configuration failed: {error}")

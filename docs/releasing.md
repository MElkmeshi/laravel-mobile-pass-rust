---
title: Releasing
weight: 6
---

## Set up each generated crate

The configurator creates `.github/workflows/release.yml` for `{{crate_name}}` and runs `scripts/setup-github.py`. The skeleton only contains a `.stub` template and must not be published.

GitHub CLI must be authenticated with Administration write access to `{{owner}}/{{repository}}`, including organization approval when required. The setup command checks that Git `origin` matches this repository, enables Discussions, disables Projects and Wiki, and creates the protected `release` environment. It verifies no required reviewers, administrator bypass disabled, and exactly one custom deployment tag rule, `v*`. It also creates and verifies an active tag ruleset restricting creation, updates and deletion of `v*` tags to maintainers and admins. Existing settings are never overwritten, even when they do not match. Configuration exits nonzero on incomplete setup but keeps the generated package, and prints remaining steps and settings links.

For offline/CI configuration use `--no-github`. Retry later with `python3 scripts/setup-github.py`. Review existing conflicts at https://github.com/{{owner}}/{{repository}}/settings/environments and features at https://github.com/{{owner}}/{{repository}}/settings. No credential is written into generated files.

1. If the crate does not exist on crates.io, make an explicitly authorized initial manual publication with a crates.io API token. Trusted publishing cannot create a new crate. The workflow also requires an existing stable registry version.
2. At https://crates.io/crates/{{crate_name}}/settings, add a GitHub trusted publisher with repository owner `{{owner}}`, repository name `{{repository}}`, workflow filename `release.yml`, and environment `release`. Use the actual generated repository, not the skeleton repository. Every generated crate needs its own trusted publisher. This step is manual because the crate must exist first.
3. Confirm GitHub setup succeeded. If access was refused or protections conflict, ask an administrator to review the linked settings. Remove required reviewers, disable administrator bypass, and use a custom deployment policy allowing only tags matching `v*`, not branches. Require an active tag ruleset restricting creation, updates and deletion of `v*` tags to maintainers and admins. These protections are not copied by GitHub's template feature; the setup command creates them.
4. Require green CI on `main` and review the package contents with `cargo package --list`. Keep Cargo.lock committed. If the manifest has `publish = false`, leave it disabled until publication is explicitly authorized, then remove it before the initial publication.

No long-lived registry token is needed in GitHub Actions. Only the publish job has `id-token: write`; `rust-lang/crates-io-auth-action@v1` exchanges OIDC credentials for a short-lived crates.io token after validation, tests and a dry run succeed.

The job also uses `actions: read` to verify the environment through GitHub's API before authentication. It requires no required reviewers, administrator bypass disabled, and exactly one custom deployment policy, a tag rule named `v*`. Missing protections, extra branch or tag deployment rules, and API access failures stop the release. If your credential cannot create these protections, an administrator must configure them manually or provide a credential with Administration write access. Do not release until setup is complete; the workflow does not create protections for you.

## Release a patch

After release authorization, update Cargo.toml, Cargo.lock and CHANGELOG.md, run the documented checks, and merge to `main`. A maintainer or admin tags that reviewed commit with `v` followed by its exact manifest version and pushes the tag. Publishing then runs automatically without deployment approval.

The workflow permits only the next stable patch of the highest stable version returned by crates.io, including yanked versions. For example, after `1.4.8`, only `v1.4.9` is allowed. It rejects major or minor bumps, skipped or repeated patches, prereleases, build metadata, tag/manifest mismatches and commits outside `main` before authentication or publication. Registry lookup failures, missing crates and crates without stable versions also stop the workflow. There is no manual dispatch trigger.

Major and minor releases need a separately reviewed and authorized release process; this workflow will not publish them.

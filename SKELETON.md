# Laravel Rust package template

This template combines `spatie/package-skeleton-laravel`'s package-provider setup with `spatie/package-skeleton-rust`'s configurator, documentation layout and quality checks. The requested `spatie/package-template-laravel` repository does not exist.

## Create a package

1. Use GitHub's "Use this template" button to create a `spatie/laravel-<name>-rust` repository.
2. Install Python 3.11+ and Rust 1.99+.
3. Run `python3 configure.py` (Windows: `py -3 configure.py`).
4. Commit the generated Cargo.lock with the package source. Public dependencies need no GitHub token.

For non-interactive use:

```sh
python3 configure.py --defaults --package-name photo-tools \
  --owner spatie --author-name 'Freek Van der Herten' \
  --author-email freek@spatie.be --author-username freekmurze \
  --description 'Work with photos in your application'
```

Supply only the short package name. `photo-tools` produces:

- Repository `laravel-photo-tools-rust`.
- Cargo package `spatie-laravel-photo-tools`.
- Library import `spatie_photo_tools`.

Framework-free packages use `spatie/package-skeleton-rust` instead. The description becomes the README H1. For ports, use the PHP package's descriptive title, adapting language-specific claims.

The interactive script validates inputs and requires confirmation before editing. `--defaults` skips confirmation. `--no-check` skips Cargo commands. Unknown placeholders and invalid metadata fail before writes. Git files, build output and binary assets are not rewritten. The script removes itself, this file, its Python tests and template-only README text, then generates Cargo.lock and runs formatting, Clippy and tests. It never creates a repository, pushes code or publishes anything.

Configuration also runs `scripts/setup-github.py` automatically. Install GitHub CLI, authenticate with repository Administration write access, and clone the generated GitHub repository before running configuration. The setup verifies `origin`, enables Discussions, disables Projects and Wiki, and creates the protected `release` environment with no required reviewers, no administrator bypass, and only `v*` tags. It creates an active tag ruleset restricting creation, updates and deletion of `v*` tags to maintainers and admins. Existing protections are verified without being overwritten. Failed or refused setup returns nonzero without removing the generated package. Use `--no-github` for offline/CI configuration and run `python3 scripts/setup-github.py` later. The helper prints exact settings links and the manual first-publication and crates.io publisher steps; these are also retained in the README. No secrets are saved.

## Replace the example

The sample exports `Config`, `Service` and `service_provider()`. `Config` derives Laravel's `Section`, with a package-specific environment variable such as `PHOTO_TOOLS_ENABLED`. The provider discovers its crate's sections during configuration and registers a lazy singleton through `spatie_package_tools::Package`. Application configuration overrides environment-backed defaults before the service reads them. Keep only setup your package needs.

Add commands with `.command::<Command>()`, routes with `.routes(...)`, embedded views with `.views(...)`, and bindings with `.register(...)`. Use the native registrar for embedded assets, middleware, errors, logging and other builders from Laravel's [package guide](https://laravel.com/rust/docs/packages). For migrations, enable package-tools' `database` feature and let the consuming application choose its database driver. `.migrations(...)` registers migrations; it does not execute them. Watch the migration directory in `build.rs` so Cargo notices added or renamed migrations. Installation steps must run through an explicitly invoked command, never automatically during boot.

Keep the provider's return type as `Package`. Applications can then call `service_provider().without_migrations()` to skip all bundled migrations, including future additions, while retaining other registrations. Add bundled migrations through `.migrations(...)`, not manual registration hooks, so the opt-out covers them. Keep auto-registration on by default and document that applications opting out must supply missing schema, including auxiliary tables.

The template selects no database driver. Do not copy all the PHP skeleton's optional resources into every package. When adding Laravel 0.3 database APIs, require `laravel-rust >=0.3.0, <1.0` and Package Tools `>=0.1.8, <1.0` with its `database` feature. Use `laravel::db::Transaction<'_>`, `Connection` and `Row`, not the removed `Any*` types or `laravel::db::sqlx`. Follow [Adding migrations](docs/usage.md#adding-migrations) and update the compatibility matrix to the new minimum.

`tests/provider.rs` uses native `configure()` / `create()` helpers with `for_testing` and `#[laravel::test]`. A host-owned route injects the service, testing default settings, final application configuration, application binding overrides and test-time swaps.

When porting a PHP package, preserve its model and queued-job replacement points through public traits, factories or configurable dispatch callbacks. Do not hide fixed implementations inside the provider.

## Documentation and CI

- `docs/_index.md` declares `title: v1`, `githubUrl` and `branch: main`; guide pages use title/weight frontmatter.
- README and recursive Markdown guides participate in rustdoc tests through build.rs. Hidden `# ` lines supply executable setup.
- Use lists rather than wide tables. Do not add compatibility or parity pages.
- CI tests the configurator, generates a sample, then checks stable Rust on Linux, macOS and Windows, MSRV 1.99.0 on Linux, and RustSec advisories.
- Laravel compatibility CI tests 0.1.0, 0.2.0, 0.3.0 and the latest release. Older framework jobs pin a compatible Package Tools version, and every job verifies that Cargo resolved only the requested framework version.
- Generated packages retain the same workflow; template-only steps are conditional on configure.py existing.
- CI validates the package file list, including nested test helpers and fixtures but excluding Python bytecode. Registry publication remains disabled with `publish = false`.
- Dependabot checks Actions weekly. Configuration enables Cargo updates for the generated package, once its manifest contains real values instead of placeholders. Review dependency pins deliberately.

Run the template tests before changing configuration:

```sh
python3 -m unittest discover -s tests -p 'test_configure.py' -v
```

## Dependencies and publication

Laravel and package-tools come from crates.io as `laravel-rust >=0.1.0, <1.0` and `spatie-laravel-package-tools >=0.1.5, <1.0`; no Git pin or framework source copy is included. Keep `publish = false` until a registry release is explicitly authorized. Configuration turns `.github/workflows/release.yml.stub` into a tag-triggered trusted-publishing workflow with the generated crate name, but publication remains disabled in the manifest. The template itself has no active release workflow and must not be published. Follow [release setup](docs/releasing.md) for each generated crate's crates.io publisher, initial manual publication and protected GitHub environment. Only the next stable registry patch can publish.

CI runs without a token by default. If a package later adds private Git dependencies, its optional `SPATIE_GITHUB_TOKEN` Actions secret enables authentication. Never put credentials in Cargo URLs, lockfiles or source files.

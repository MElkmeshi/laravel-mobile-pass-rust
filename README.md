# {{description}}

Registry publication is disabled while this package is under development.

<!--delete-->
---
Use this template to create a Laravel Rust package:

1. Press "Use this template" and create a repository named `laravel-<name>-rust`.
2. Install [GitHub CLI](https://cli.github.com/), run `gh auth login` with repository Administration write access, and clone your new repository with its GitHub `origin` remote.
3. Run `python3 configure.py` (Windows: `py -3 configure.py`) to replace the placeholders, configure GitHub settings and remove the template-only files. Use `--no-github` for offline/CI configuration.
4. Have fun creating your package.

Requires Python 3.11+ for configuration and [Rust](https://rustup.rs/) 1.99+ for the library. See [SKELETON.md](SKELETON.md) for template maintenance and non-interactive use. This template follows `spatie/package-skeleton-laravel` and `spatie/package-skeleton-rust`; there is no `spatie/package-template-laravel` repository.

---
<!--/delete-->
{{description}}

## Support us

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Installation

Requires Rust 1.99+, `laravel-rust >=0.1.0, <1.0` and `spatie-laravel-package-tools >=0.1.5, <1.0` from crates.io. Use a path dependency during development:

```toml
[dependencies]
{{crate_name}} = { path = "../{{repository}}" }
laravel = { package = "laravel-rust", version = ">=0.1.0, <1.0", default-features = false }
```

For another repository, use a Git dependency pinned to a reviewed commit. Registry publication is disabled with `publish = false`. No GitHub token is needed for the template's public dependencies. See [installation and setup](docs/installation-and-setup.md).

## Usage

```rust
# #[tokio::main]
# async fn main() {
use laravel::{Application, config::Env};
use {{crate_import}}::{Config, Service, service_provider};

let app = Application::configure()
    .replace_env(Env::default())
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .create();

assert!(app.config().section::<Config>().enabled);
assert!(app.resolve::<Service>().await.enabled);
# }
```

See the [usage guide](https://github.com/{{owner}}/{{repository}}/blob/main/docs/usage.md).

The provider discovers its derived `Config` section before application configuration. Set `{{env_prefix}}_ENABLED=false` to disable the example service, or override individual fields with `config.section_mut::<Config>()` in `with_config`. Invalid environment values stop startup. Application service bindings still take precedence over the package singleton.

The example runs inside an application's async runtime; rustdoc supplies a hidden Tokio entry point. Real applications can keep their normal environment loading instead of `replace_env(Env::default())`.

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

See [all quality checks](https://github.com/{{owner}}/{{repository}}/blob/main/docs/testing.md). Native Laravel tests send requests through a host route to verify defaults, configuration overrides and service replacements. The README and Markdown guides are tested by rustdoc, including setup on hidden `# ` lines.

## Changelog

See [CHANGELOG.md](https://github.com/{{owner}}/{{repository}}/blob/main/CHANGELOG.md).

## Contributing

See [CONTRIBUTING.md](https://github.com/{{owner}}/{{repository}}/blob/main/CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).

Using an AI coding agent? Load Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices) when writing or reviewing code in this package.

### Release setup

Configuration automatically enables Discussions, disables Projects and Wiki, and creates the `release` environment without required reviewers, with administrator bypass disabled and exactly one custom deployment tag rule, `v*`. An active tag ruleset restricts creation, updates and deletion of `v*` tags to maintainers and admins. Existing protections are verified, never overwritten. Setup requires an authenticated GitHub CLI with Administration write access and organization approval where applicable. No token is stored in this repository.

If setup was skipped or refused, authenticate and run `python3 scripts/setup-github.py`. Review conflicts at [environment settings](https://github.com/{{owner}}/{{repository}}/settings/environments); repository features are at [settings](https://github.com/{{owner}}/{{repository}}/settings). The command exits nonzero if setup remains incomplete, leaves the configured files in place, and prints the remaining steps:

1. Review Cargo.toml and `cargo package --list`, and require [green CI](https://github.com/{{owner}}/{{repository}}/actions/workflows/ci.yml).
2. Obtain explicit authorization for the first stable manual crates.io publication. If the manifest has `publish = false`, remove it only when authorized. Use a local crates.io token for this initial publication, not a GitHub Actions secret. Trusted publishing cannot create a new crate.
3. After the crate exists, open [{{crate_name}} settings](https://crates.io/crates/{{crate_name}}/settings) and add a GitHub trusted publisher: owner `{{owner}}`, repository `{{repository}}`, workflow `release.yml`, environment `release`.

The configurator never tags, pushes or publishes. Later authorized releases use the generated workflow and must be the next stable patch on `main`; major and minor releases are rejected. See [releasing](docs/releasing.md).

## Security Vulnerabilities

Report vulnerabilities privately using the instructions in [SECURITY.md](https://github.com/{{owner}}/{{repository}}/blob/main/SECURITY.md).

## Credits

- [{{author_name}}](https://github.com/{{author_username}})
- [All contributors](https://github.com/{{owner}}/{{repository}}/graphs/contributors)

## License

The MIT License (MIT). See [LICENSE.md](https://github.com/{{owner}}/{{repository}}/blob/main/LICENSE.md).

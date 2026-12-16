---
title: Installation
weight: 3
---

Requires Rust 1.99+, `laravel-rust >=0.1.0, <1.0` and `spatie-laravel-package-tools >=0.1.5, <1.0` from crates.io. Registry publication of this package is disabled.

For local development:

```toml
[dependencies]
{{crate_name}} = { path = "../{{repository}}" }
laravel = { package = "laravel-rust", version = ">=0.1.0, <1.0", default-features = false }
```

For a different repository, use a Git dependency with a reviewed revision:

```toml
[dependencies]
{{crate_name}} = { git = "https://github.com/{{owner}}/{{repository}}", rev = "<reviewed-commit>" }
```

The template's dependencies are public, so local development and CI need no GitHub token. If your package later adds private Git dependencies, authenticate through your normal Git credential manager. CI optionally uses the repository Actions secret `SPATIE_GITHUB_TOKEN` when set. Template secrets are not copied into generated repositories, and pull requests from forks do not receive secrets. Never include a token in a dependency URL or commit it in Cargo.lock.

Register the provider explicitly as shown in [usage](usage.md). Its config hook discovers this package's `Section` defaults from the environment; provider registration itself remains explicit. No database driver is enabled by this template. Laravel's default features stay disabled so installing this package does not force Inertia or a view engine on an application.

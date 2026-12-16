---
title: Usage
weight: 4
---

Register the provider and override package defaults in the application's configuration:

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
    .with_config(|config, _| {
        config.section_mut::<Config>().enabled = false;
    })
    .create();

assert!(!app.config().section::<Config>().enabled);
assert!(!app.resolve::<Service>().await.enabled);
# }
```

`replace_env(Env::default())` isolates the example from local environment files. A real application can use its normal environment loading.

`service_provider()` returns `spatie_package_tools::Package`, which implements the native `ServiceProvider` trait. Package defaults run before application overrides. The `Service` singleton reads the final settings when first resolved. Handlers can request it with `Inject<Service>`, and applications can replace it in `with_services` or use `app.swap` in tests.

`Config` derives `laravel::config::Section`. The provider calls `config.discover(env!("CARGO_CRATE_NAME"), env)` in its config hook, opting this package into native section discovery. Set `{{env_prefix}}_ENABLED=false` in the application's environment to disable the example service. Missing values keep the default `true`; malformed booleans stop startup instead of silently reverting to the default. Application `with_config` callbacks run afterward and can change individual fields as shown above.

The example has no database driver, migrations, commands, routes or views. Add only the setup your package needs; registration must not run installation tasks.

Follow Laravel's [package development guide](https://laravel.com/rust/docs/packages) when adding resources. Embed views and assets so the installed crate works without its source tree. Applications override package views in `resources/views/vendor/<namespace>/` and assets in `public/vendor/<namespace>/`. Migration macros also need a directory watch in `build.rs`. Keep test-only drivers and view engines in dev-dependencies, and confirm embedded resources and nested test helpers appear in `cargo package --list` before publishing.

## Adding migrations

For Laravel Rust 0.3 database packages, require `laravel-rust >=0.3.0, <1.0` and `spatie-laravel-package-tools >=0.1.8, <1.0`, enable package-tools' `database` feature, and let the application select its driver. Add embedded migrations with `.migrations(spatie_package_tools::migrations!("database/migrations"))`. This package-tools macro remains an expression; Laravel's native macro uses a module-level declaration, `laravel::db::migrations!(fn migrations = "database/migrations");`.

Migration functions import `laravel::db::Transaction` and use the signature `pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()>`. Laravel 0.3 removed `AnyTransaction`, `AnyConnection`, `AnyRow` and `laravel::db::sqlx`; use `Transaction`, `Connection`, `Row` and the types re-exported directly from `laravel::db`. The old generic `Transaction` cannot share this signature, so database packages using these APIs need the 0.3 minimum rather than claiming 0.1 compatibility. Read the installed framework's `docs/upgrade.md` and Laravel's [upgrade instructions](https://laravel.com/rust/docs/upgrading) when changing framework versions.

Keep returning `Package` so applications can register `service_provider().without_migrations()`
when they own the schema. Do not register bundled migrations manually inside `.register(...)`,
because those hooks are not affected by the opt-out.

Auto-registration is enabled by default. Opting out skips all bundled migrations, including
future additions, without disabling other provider features. Unlike PHP's published migration
files, Rust migrations are embedded in the crate. The application must supply any missing
schema, such as a package's temporary-upload table, and check compatibility itself.

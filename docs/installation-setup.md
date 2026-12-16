---
title: Installation & setup
weight: 4
---

Pull the package in with Cargo:

```bash
cargo add spatie-laravel-mobile-pass@~0.1.0
```

For a local checkout, use `cargo add spatie-laravel-mobile-pass --path ../laravel-mobile-pass-rust`.

Your application needs Laravel Rust 0.3 with a database driver. For SQLite:

```bash
cargo add laravel-rust@0.3 --rename laravel --no-default-features --features database-sqlite
```

Register the package provider in your application:

```rust,no_run
use laravel::Application;
use spatie_mobile_pass::service_provider;

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .create();
```

## Getting credentials from Apple and Google

Each platform wants its own credentials before you can issue passes. Follow the walkthrough for whichever platforms you plan to support:

- [Getting credentials from Apple](getting-credentials-from-apple.md)
- [Getting credentials from Google](getting-credentials-from-google.md)

Each guide walks you through what to register, which keys to download, and the environment variables to set.

## Configuring the package

The provider discovers a typed `Config` section from the environment. There is no config file to publish. You can change individual settings in your application's `with_config` callback:

```rust,no_run
use laravel::Application;
use spatie_mobile_pass::{Config, service_provider};

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .with_config(|config, _| {
        config.section_mut::<Config>().route_prefix = "/mobile-pass".into();
    })
    .create();
```

Credentials default to empty strings. Configure the platforms you use:

```dotenv
MOBILE_PASS_APPLE_ORGANIZATION_NAME=Spatie
MOBILE_PASS_APPLE_TYPE_IDENTIFIER=pass.be.spatie
MOBILE_PASS_APPLE_TEAM_IDENTIFIER=YOUR_TEAM_ID
MOBILE_PASS_APPLE_CERTIFICATE_PATH=/absolute/path/to/certificate.p12
MOBILE_PASS_APPLE_CERTIFICATE_PASSWORD=your-certificate-password
MOBILE_PASS_APPLE_WWDR_PATH=/absolute/path/to/wwdr.pem
MOBILE_PASS_APPLE_WEBSERVICE_SECRET=your-random-secret-at-least-16-characters
MOBILE_PASS_APPLE_WEBSERVICE_HOST=https://example.com
MOBILE_PASS_APPLE_PER_PASS_TOKENS=false
MOBILE_PASS_APPLE_WEBSERVICE_ACCEPT_SHARED_SECRET=true
APP_URL=https://example.com

MOBILE_PASS_GOOGLE_ISSUER_ID=3388000000022000000
MOBILE_PASS_GOOGLE_KEY_PATH=/absolute/path/to/service-account.json
MOBILE_PASS_GOOGLE_ORIGINS=https://example.com

MOBILE_PASS_ROUTES=true
MOBILE_PASS_ROUTE_PREFIX=
MOBILE_PASS_QUEUE_CONNECTION=
MOBILE_PASS_QUEUE_NAME=default
```

Use `MOBILE_PASS_APPLE_CERTIFICATE` instead of a certificate path for base64 PKCS12 contents. Use `MOBILE_PASS_GOOGLE_KEY` instead of a key path for JSON or base64 JSON. Do not configure both sources for the same credential.

`MOBILE_PASS_GOOGLE_ORIGINS` accepts comma-separated origins. `MOBILE_PASS_APPLE_PUSH_BASE_URL` and `MOBILE_PASS_GOOGLE_API_BASE_URL` override the vendor endpoints for integration tests. Keep the production defaults for normal use.

When `MOBILE_PASS_APPLE_WEBSERVICE_HOST` is empty, the package uses `APP_URL` if it is HTTPS. Without both a secret and an HTTPS host, new passes omit the update web service credentials.

Set `APP_KEY` before enabling per-pass tokens with `MOBILE_PASS_APPLE_PER_PASS_TOKENS=true`. Existing shared-token passes may still authenticate when `MOBILE_PASS_APPLE_WEBSERVICE_ACCEPT_SHARED_SECRET=true`. Turn that compatibility setting off once those passes have been replaced.

## Migrating the database

The package keeps track of generated passes, Apple device registrations, personalization, and Google save/remove events in your database. Its migrations are embedded and registered by the provider. Run them through your application's CLI:

```bash
cargo run -- migrate
```

The migrations create `mobile_passes`, `apple_mobile_pass_devices`, `apple_mobile_pass_registrations`, `apple_mobile_pass_personalizations`, and `mobile_pass_google_events`.

If your application owns the schema, register `service_provider().without_migrations()` and provide compatible tables yourself.

## Registering the routes

The provider registers the Apple web service and Google callback routes automatically. The default prefix is `/passkit/v1`.

Set `MOBILE_PASS_ROUTE_PREFIX=/mobile-pass` to use `/mobile-pass/passkit/v1`, or set `MOBILE_PASS_ROUTES=false` when your application provides its own routes. Keep `MOBILE_PASS_APPLE_WEBSERVICE_HOST` set to your public HTTPS origin. The package appends the configured route prefix when generating the pass's web service URL.

The default Apple `webServiceURL` ends in `/passkit`, not `/passkit/v1`. Wallet appends `/v1` when making requests. These routes have no `/api` prefix.

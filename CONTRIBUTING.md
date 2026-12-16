# Contributing

Please read [Spatie's contribution guidelines](https://github.com/spatie/.github/blob/main/CONTRIBUTING.md).

For Rust changes, run the test commands in the [README](README.md#testing), `cargo fmt --all -- --check`, and `cargo clippy --locked --all-targets --features laravel/database-sqlite -- -D warnings`. Include a regression test for a bug fix and update the Markdown examples when changing the public API. Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/). Public types should implement `Debug`. Fallible operations should return typed errors rather than panic on expected failures.

Keep Cargo.lock committed, including for this library, to make CI and advisory checks reproducible.

After 0.1.0, releases increment the patch version only. The release workflow uses crates.io trusted publishing and rejects minor and major version changes. Verify the archive with `cargo publish --locked --dry-run --features laravel/database-sqlite` before tagging an authorized release.

---
title: Testing your passes
weight: 7
---

Test mobile passes at two levels. In automated tests, inspect payloads and exercise workflows with local platform fixtures. For manual testing, check the result in a real wallet app. Neither replaces the other.

## In your test suite

The package's `tests/` directory demonstrates the supported payload and protocol workflows. Run it with Cargo:

```bash
cargo test --locked --all-targets --all-features --features laravel/database-sqlite
cargo test --locked --doc --all-features --features laravel/database-sqlite
```

The second command checks the README and every Markdown page under `docs/`. Self-contained builder examples execute without credentials. Examples that need an application database or real credentials use `no_run`, so rustdoc compiles them without issuing passes.

The explicit feature selects a database driver for Laravel. Use it for the package's CI and documentation builds too. A publication dry run needs the same driver selection, `cargo publish --dry-run --locked --features laravel/database-sqlite`, after publication has been authorized and the manifest permits it.

### Apple

Build and inspect payloads without signing or contacting Apple:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldType};

let payload = ApplePassBuilder::airline()
    .organization_name("Spatie")
    .description("Flight ticket")
    .pass_type_identifier("pass.be.spatie")
    .team_identifier("TEAM123")
    .add_field(FieldType::Auxiliary, "seat", "12A")
    .update_field("seat", "13A", None, None)
    .data()?;

assert_eq!(payload["boardingPass"]["auxiliaryFields"][0]["value"], "13A");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

For signed bundle tests, generate a throwaway PKCS12 identity and use `PkPassReader` to inspect the pass and verify its signature. `tests/apple.rs` demonstrates this without an Apple account.

Replace `WalletActions` or `UpdateDispatcher` in application tests to record update pushes instead of sending APNs requests. For HTTP-level integration tests, point `MOBILE_PASS_APPLE_PUSH_BASE_URL` at a local fixture server.

### Google

Use `compile()` to inspect Class and Object payloads without OAuth or HTTP requests. `GoogleWalletClient::with_access_token()` accepts an HTTP client, base URL, and fixed test token for local server tests. This avoids a real OAuth request.

`tests/google.rs` demonstrates local REST fixtures and ECv2SigningOnly callback verification with throwaway signing keys. Build a signed callback, provide the matching root-key fixture, and test tampering, expiry, and recipient mismatches as well as the valid path.

## Manually verifying a pass renders

Payload tests can't prove a wallet renders the pass as intended.

### Apple with an iPhone

Generate `mobile_pass.add_to_wallet_url().await` in a configured application, open the URL in Safari on the phone, and tap Add. Test an update after installation too, since the registration and APNs flow only happens after the user adds the pass.

### Google without an Android device

You still need an Android surface to inspect the installed pass. Common options are:

1. A Google Play-enabled Android emulator on a machine with hardware virtualization. Sign in and install Google Wallet. Pass saving and rendering are separate from NFC testing.
2. Save in desktop Chrome while signed into the same Google account, then inspect the pass in Wallet on an Android device or supported emulator.
3. Use Google's [wallet-lab-tools preview](https://wallet-lab-tools.web.app/) for an approximation of the layout. Don't submit production user data to a preview tool.
4. Fetch the saved Class with `GooglePassClass::find()` and compare its `fields()` to your expected values. This checks the round-trip, not device rendering.
5. Use a remote real-device provider when you need hardware you don't own.

Browser device emulation doesn't run Android Wallet and isn't a substitute for these checks.

## Integration testing against a real issuer

Use a separate staging issuer and test credentials for real API checks. Save a Class and Object, fetch them back, and inspect the result. These tests need explicit credentials and make real changes on the issuer account.

Google Wallet has no dry-run mode. Don't run issuer tests as part of a credential-free test suite, and don't point them at production by default.

## Queueing in tests

Replace `UpdateDispatcher` to record job dispatches without processing them, or use Laravel's queue testing tools. Assert that a model update dispatches `PushPassUpdateJob`, then test the job separately with fake `WalletActions`.

Keep a test for the real provider and native model event as well. A test that calls your fake dispatcher directly won't catch a missing update listener.

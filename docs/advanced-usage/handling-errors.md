---
title: Handling errors
weight: 1
---

Wallet operations return `Result` values. The standalone Apple and Google modules expose `apple::Error` and `google::Error`. Application-integrated operations use `laravel::Result` and preserve the underlying error.

Use `?` to propagate failures to your application's error handler. Match a module's error variants when you can recover locally.

## Validation errors

Apple's `data()` and Google's `compile()` validate the payload before generation or requests. Missing required fields return `Error::InvalidPass` in the relevant module:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Error};

let result = ApplePassBuilder::event_ticket().description("Ticket").data();
assert!(matches!(result, Err(Error::InvalidPass(_))));
```

Apple needs a description, organization name, pass type identifier, team identifier, and serial number. A serial is generated at builder construction. `save_apple()` applies configured metadata before validation.

Google Objects need a Class. Class validation also checks the required fields for its kind. These local checks don't replace validation by Google's API.

## Configuration errors

Check credentials and endpoint settings when setup fails:

- Google credentials need `MOBILE_PASS_GOOGLE_KEY` or `MOBILE_PASS_GOOGLE_KEY_PATH`, with an issuer ID. Configure one key source, not both.
- Apple signing needs exactly one certificate source, its password, and the appropriate certificate chain.
- Apple update web services require an HTTPS host and a secret of at least 16 characters. Per-pass tokens also require `APP_KEY`.
- Apple personalization requires NFC. Compiling without it returns `apple::Error::PersonalizationRequiresNfc`.

See the credential guides for the full environment settings. Don't include credential contents in error logs.

## Platform mismatches

`MobilePass::update_field()` and `builder()` are Apple-only. They reject a Google pass with an application error. For Google updates, patch `content.googleObjectPayload` instead. See [Updating a pass](../basic-usage/updating-a-pass.md).

## Download errors

`generate()`, `download()`, and `to_mail_attachment()` require an Apple pass. Google passes are not files. Use `add_to_wallet_url()` or `to_response()` to deliver them.

## Google Wallet request failures

`google::Error::Request` retains the HTTP status, body, and endpoint from a rejected Wallet request:

```rust
use spatie_mobile_pass::google::Error;

fn report_wallet_error(error: &Error) {
    if let Error::Request { status, endpoint, .. } = error {
        eprintln!("Google Wallet request to {endpoint} failed with status {status}");
    }
}
```

Duplicate or malformed identifiers, invalid payloads, and revoked credentials are common causes. Inspect the response body privately for field-level errors. A 404 from `GooglePassClass::find()` returns `None` instead.

## Apple Wallet request failures

The APNs update action propagates non-success responses as HTTP errors. A 410 means the token is stale, so the default action removes that registration rather than treating it as a general push failure.

For repeated rejections, check the pass-type certificate, password, topic, and push token. Network and TLS failures also propagate. Synchronous pushes fail in the current request. Queued pushes follow your application's retry and failure policy.

## Certificate signing failures

Apple signing can return `InvalidCertificate`, `Crypto`, or `Io`, depending on whether the certificate is incomplete, OpenSSL rejects it, or reading the file fails. Check `MOBILE_PASS_APPLE_CERTIFICATE_PATH`, `MOBILE_PASS_APPLE_CERTIFICATE`, `MOBILE_PASS_APPLE_CERTIFICATE_PASSWORD`, and `MOBILE_PASS_APPLE_WWDR_PATH`.

The reader also distinguishes invalid archives from signature or integrity verification failures. See [Reading stored passes](reading-stored-passes.md).

## Missing image files

`apple::Image::new()` checks local paths immediately. Missing files return `apple::Error::InvalidAsset`. Unsafe image or archive names also return `InvalidAsset`. Standalone remote images need a resolver, otherwise generation returns `RemoteImage`.

Google images need public URLs. A local path won't be uploaded or hosted for you.

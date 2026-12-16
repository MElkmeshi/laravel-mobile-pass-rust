---
title: Generating your first pass
weight: 1
---

Say you're selling event tickets. After checkout, you want the user to tap a button and add the ticket to their wallet. Build the pass, store it, and send the wallet response.

If you want to see finished passes first, the [live demo](https://mobile-pass-demo.spatie.be) shows the supported pass types and update flows. It runs the PHP package. Source is at [spatie/laravel-mobile-pass-demo](https://github.com/spatie/laravel-mobile-pass-demo).

## Before you start

Register the provider and migrate your database as described in [Installation & setup](../installation-setup.md). Grab credentials for the platforms you want to support:

- [Getting credentials from Apple](../getting-credentials-from-apple.md)
- [Getting credentials from Google](../getting-credentials-from-google.md)

Passes can belong to any application model through `model_type` and `model_id`. You don't need to add a trait to your user model. See [Associating a pass with a model](#associating-a-pass-with-a-model) below.

## Building a pass

Here's an Apple Wallet event ticket. Run this inside your booted application's async context, with credentials configured and migrations applied:

```rust,no_run
# async fn issue() -> laravel::Result<()> {
use spatie_mobile_pass::save_apple;
use spatie_mobile_pass::apple::{
    ApplePassBuilder, FieldContent, FieldType,
};

let mobile_pass = save_apple(
    ApplePassBuilder::event_ticket()
        .organization_name("Fab Four Promotions")
        .serial_number("BTL-SHEA-0042")
        .description("The Beatles at Shea Stadium")
        .add_field(FieldType::Primary, "event", "Beatles Live at Shea")
        .field(
            FieldType::Secondary,
            FieldContent::new("attendee")
                .value("John Lennon")
                .label("Name"),
        )
        .add_field(FieldType::Auxiliary, "seat", "Floor A, Row 12")
).await?;

let response = mobile_pass.to_response().await?;
# let _ = response;
# Ok(())
# }
```

The field keys, such as `event`, `attendee`, and `seat`, are identifiers you pick. Use them later to update a specific field. `add_field()` gives the field a title-cased label. Use `FieldContent::label()` when you want a different label.

`FieldType` chooses the zone, either `Header`, `Primary`, `Secondary`, `Auxiliary`, or `Back`. See [Field zones](../apple-wallet/field-zones.md) for the layout rules.

`save_apple()` returns a `MobilePass` model. The fields, image references, and barcode live in the `mobile_passes` table. A signed `.pkpass` is generated when the user downloads it.

Return `mobile_pass.to_response().await` from your handler to serve the pass. The user sees the preview in Apple Wallet and taps Add. For updatable passes, Apple calls your app to register the device. The package stores that link in `apple_mobile_pass_registrations`. That link lets you push updates later.

## What about Google?

Google requires a Class, a shared template for a batch of passes, before you issue individual Objects. Declare it once per event. See [Pass classes](../google-wallet/pass-classes.md).

Once that Class exists, build and save a ticket for one attendee:

```rust,no_run
# async fn issue() -> laravel::Result<()> {
use spatie_mobile_pass::{Config, save_google};
use spatie_mobile_pass::google::{BarcodeType, GooglePassBuilder, PassKind};

let config = laravel::config();
let ticket = GooglePassBuilder::new(
    PassKind::EventTicket,
    &config.section::<Config>().google_issuer_id,
)
    .set_class("beatles-shea-1965")
    .set_attendee_name("John Lennon")
    .set_section("Floor A")
    .set_row("12")
    .set_seat("24")
    .set_barcode(BarcodeType::Qr, "TICKET-12345", None);

let mobile_pass = save_google(&ticket).await?;
let response = mobile_pass.to_response().await?;
# let _ = response;
# Ok(())
# }
```

`save_google()` creates or patches the Object on Google's servers and inserts a row in `mobile_passes`. `to_response()` redirects the user to Google's save URL. For Apple it serves the signed download. The response follows the pass's platform, not the user's browser.

See [Updating a pass](updating-a-pass.md) for both update flows.

## Associating a pass with a model

Saving a pass doesn't automatically associate it with a user. Call `attach_to()` after creating it:

```rust,no_run
# async fn associate(mut mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
mobile_pass.attach_to("users", 42).await?;
# Ok(())
# }
```

Choose a stable `model_type` string for your application. Retrieve the associated passes through `PassStore::for_model()`, or query `MobilePass` directly. See [Retrieving mobile passes](retrieving-mobile-passes.md).

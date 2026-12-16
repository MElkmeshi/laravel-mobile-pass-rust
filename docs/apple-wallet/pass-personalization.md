---
title: Pass personalization
weight: 7
---

Apple Wallet lets you collect customer information from a pass. A loyalty card can request an email address, postal code, phone number, or name without redirecting the user to your website.

Personalization is Apple-only and requires NFC. Configuring it without an NFC payload returns `apple::Error::PersonalizationRequiresNfc` when the builder compiles.

## Setting up personalization

Pass a `Personalization` value to `personalization()`. Set the description shown in Wallet, required fields, and optional terms:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, NfcPayload, Personalization, PersonalizationField};

let settings = Personalization {
    terms_and_conditions: Some("We'll use your email for loyalty updates. You can unsubscribe anytime.".into()),
    ..Personalization::new("Complete your profile to unlock rewards", [
        PersonalizationField::Name,
        PersonalizationField::EmailAddress,
    ])
};

let builder = ApplePassBuilder::store_card()
    .nfc(NfcPayload::new("Tap to earn points", "your-base64-p256-public-key"))
    .personalization(settings);
# let state = builder.organization_name("Spatie").description("Member card").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").state()?;
# assert!(state.personalization.is_some());
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

The four fields are `PersonalizationField::Name`, `PostalCode`, `EmailAddress`, and `PhoneNumber`.

You can call `nfc()` and `personalization()` in either order. The NFC check happens when you compile or save the pass, not when you set either value. The placeholder public key above demonstrates the builder only. Use a real reader key and Apple's NFC entitlement before issuing the pass.

## Personalization logo

Add an image with `image(ImageType::PersonalizationLogo, image)`. As with other Apple images, 1x is required and 2x and 3x paths are optional. See [Adding images](../basic-usage/adding-images.md).

## Handling the personalization endpoint

The provider registers `POST /passkit/v1/passes/{passTypeId}/{passSerial}/personalize`. The configured route prefix applies here too. The endpoint authenticates the pass, signs the submitted token, and records the information.

## Listening for personalization

The package dispatches `PassPersonalized` after a successful submission. Use your application listener to create an account, sync a CRM, or send a welcome email:

```rust
use laravel::event::{Event, listener};
use spatie_mobile_pass::events::PassPersonalized;

#[listener]
async fn collect_profile(event: Event<PassPersonalized>) -> laravel::Result<()> {
    let email = event.submitted_info.get("emailAddress");
    let pass_id = event.pass.id;
    // Apply your application's account and consent rules here.
    let _ = (email, pass_id);
    Ok(())
}
```

`submitted_info` is the JSON `requiredPersonalizationInfo` value Wallet sent. Apple controls its structure and key names. Inspect the fields your pass requested instead of assuming every submission contains the same keys.

Register the listener through Laravel's native discovery. See [Events](../advanced-usage/events.md). Wallet can retry the same submission, so make the listener idempotent.

## Why you handle account creation

Apple's specification places account creation on your server. The package records the submission and dispatches the event. Your application decides whether to create an account, update a user, or sync another system.

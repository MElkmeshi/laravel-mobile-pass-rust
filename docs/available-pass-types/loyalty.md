---
title: Loyalty card
weight: 5
---

Loyalty cards cover membership programs, frequent-buyer cards, and stamp cards. Apple calls this a store card. Google calls it a loyalty pass.

## Apple

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldContent, FieldType};

let builder = ApplePassBuilder::store_card()
    .organization_name("Spatie Rewards")
    .serial_number("CARD-USER-7842")
    .description("Spatie Rewards member card")
    .field(FieldType::Primary, FieldContent::new("balance").value("1,250").label("Points"))
    .add_field(FieldType::Secondary, "member", "Ringo Starr")
    .add_field(FieldType::Secondary, "tier", "Gold");
# let payload = builder.pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["storeCard"]["primaryFields"][0]["label"], "Points");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

## Google

Declare the Class once per program, with its brand, colors, and labels. Create an Object per member:

```rust
use spatie_mobile_pass::google::{GooglePassBuilder, GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::Loyalty, "3388000000022000000", "spatie-rewards")
    .set_issuer_name("Spatie")
    .set_program_name("Spatie Rewards")
    .set_program_logo_url("https://cdn.example.com/spatie-logo.png")
    .set_account_name_label("Member")
    .set_account_id_label("Member ID")
    .set_background_color("#1d72b8");

let member = GooglePassBuilder::new(PassKind::Loyalty, "3388000000022000000")
    .set_class("spatie-rewards")
    .set_account_id("USER-7842")
    .set_account_name("Ringo Starr")
    .set_balance_string("1,250 points");
# assert_eq!(class.compile()?["programName"], "Spatie Rewards");
# assert_eq!(member.compile()?.google_object_payload["accountId"], "USER-7842");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

Save the Class with `save(&client).await` before creating member passes. See [Pass classes](../google-wallet/pass-classes.md).

### Hero images

A hero image is the banner across the front of the card. Set a program default with `set_hero_image_url()` on the Class. Use the same method on the Object to override it for one member. When an Object has no hero image, Google falls back to the Class image.

The background color belongs to the Class. Google doesn't support a per-member background color on loyalty Objects.

### Labels and a second value on the card face

`set_balance_label()` sets the caption above the balance. Without it, Google falls back to a locale default.

`set_secondary_balance_string()` or `set_secondary_balance_micros()`, together with `set_secondary_balance_label()`, render a second label/value pair next to the balance. `set_account_name()` appears in the details section instead.

```rust
use spatie_mobile_pass::google::{GooglePassBuilder, PassKind};

let member = GooglePassBuilder::new(PassKind::Loyalty, "3388000000022000000")
    .set_class("spatie-rewards")
    .set_account_id("USER-7842")
    .set_balance_string("1,250")
    .set_balance_label("Points")
    .set_secondary_balance_string("Gold")
    .set_secondary_balance_label("Tier");
# assert_eq!(member.compile()?.google_object_payload["secondaryLoyaltyPoints"]["label"], "Tier");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

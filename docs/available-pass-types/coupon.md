---
title: Coupon
weight: 4
---

Coupons cover discount codes and limited-time offers. Apple calls them coupons. Google calls them offers.

## Apple

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldContent, FieldType};

let builder = ApplePassBuilder::coupon()
    .organization_name("Spatie Store")
    .serial_number("COUPON-SUMMER26")
    .description("20% off everything this summer")
    .field(FieldType::Primary, FieldContent::new("offer").value("20%").label("Save"))
    .add_field(FieldType::Secondary, "expires", "2026-08-31");
# let payload = builder.pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["coupon"]["primaryFields"][0]["label"], "Save");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

## Google

Declare the Class once per offer, with its title, fine print, and visuals. Create an Object per redeemer:

```rust
use spatie_mobile_pass::google::{GooglePassBuilder, GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::Offer, "3388000000022000000", "summer-2026-20off")
    .set_issuer_name("Spatie Store")
    .set_title("Save 20% this summer")
    .set_provider("Spatie")
    .set_redemption_channel("ONLINE")
    .set_fine_print("One use per customer. Expires 2026-08-31.")
    .set_logo_url("https://cdn.example.com/spatie-logo.png");

let offer = GooglePassBuilder::new(PassKind::Offer, "3388000000022000000")
    .set_class("summer-2026-20off")
    .set_title("20% off for Dan")
    .set_redemption_code("DAN20SUMMER");
# assert_eq!(class.compile()?["title"], "Save 20% this summer");
# assert_eq!(offer.compile()?.google_object_payload["redemptionCode"], "DAN20SUMMER");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

Call `class.save(&client).await` to save the Class on Google, then save the Object through the package service. See [Generating your first pass](../basic-usage/generating-your-first-pass.md).

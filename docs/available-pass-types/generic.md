---
title: Generic
weight: 6
---

When none of the other pass types fit, use generic. It's useful for conference badges, access passes, and identification cards.

## Apple

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldType, PosterFieldType, FieldContent};

let builder = ApplePassBuilder::generic()
    .organization_name("Spatie Conference")
    .serial_number("BADGE-042")
    .description("Conference attendee badge")
    .add_field(FieldType::Primary, "name", "Ringo Starr")
    .add_field(FieldType::Secondary, "track", "All-access");
# let payload = builder.clone().pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["generic"]["primaryFields"][0]["value"], "Ringo Starr");

let builder = builder
    .poster_field(PosterFieldType::Header, FieldContent::new("event").value("Spatie Conference 2026"))
    .poster_field(PosterFieldType::Primary, FieldContent::new("track").value("All-access"));
# let payload = builder.pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["posterGeneric"]["primaryFields"][0]["value"], "All-access");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Generic passes support Apple's poster layout through `poster_field()`. Choose `PosterFieldType::Header`, `Primary`, `Footer`, or `Back`. Adding any poster field creates the `posterGeneric` block. Wallet renders only the first poster footer field.

Set an `ImageType::Artwork` image too, since the poster layout renders it as a full background. See [Adding images](../basic-usage/adding-images.md).

Keep filling the regular fields. Older devices don't understand `posterGeneric`, and the builder won't stop you from shipping a pass that only carries poster fields.

## Google

Declare the Class once per use case, then create an Object per person:

```rust
use spatie_mobile_pass::google::{GooglePassBuilder, GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::Generic, "3388000000022000000", "spatie-conference-badge")
    .set_issuer_name("Spatie Conference")
    .set_card_title("Spatie Conference 2026")
    .set_subheader("Attendee badge")
    .set_logo_url("https://cdn.example.com/conf-logo.png");

let badge = GooglePassBuilder::new(PassKind::Generic, "3388000000022000000")
    .set_class("spatie-conference-badge")
    .set_header("Ringo Starr")
    .set_card_title("All-access badge")
    .set_subheader("Speaker");
# assert!(class.compile()?.is_object());
# assert_eq!(badge.compile()?.google_object_payload["header"]["defaultValue"]["value"], "Ringo Starr");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

The builders above don't send requests. Save the Class with a configured client before issuing passes against it.

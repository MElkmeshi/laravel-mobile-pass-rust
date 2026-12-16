---
title: Apple-specific methods
weight: 2
---

These Apple-only setters add small customizations to the essentials covered in [Generating your first pass](../basic-usage/generating-your-first-pass.md).

## Colors

Background color is covered in [Adding images](../basic-usage/adding-images.md). Use `Color` for foreground and label colors:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Color};

let builder = ApplePassBuilder::event_ticket()
    .foreground_color(Color::from_hex("#ffffff")?)
    .label_color(Color::from_hex("#a7c7e7")?);
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["foregroundColor"], "rgb(255, 255, 255)");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Both are optional. Apple picks defaults if you skip them.

## Download name

The download filename defaults to the pass's serial number. Call `download_name("Beatles-Shea-Ticket")` to set a friendlier name without the `.pkpass` extension.

## Total price

Record a monetary value with `total_price()`. This is useful on event tickets and coupons:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Price};

let builder = ApplePassBuilder::event_ticket()
    .total_price(Price::new("49.50", "USD"));
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["semantics"]["totalPrice"]["amount"], "49.50");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

The value lands in `semantics.totalPrice`, so Apple can surface it consistently in Wallet and Mail previews.

## Sharing

Wallet shows a Share button on the back of a pass by default. Hide it with `sharing_prohibited(true)`.

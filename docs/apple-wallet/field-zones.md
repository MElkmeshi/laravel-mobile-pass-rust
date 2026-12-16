---
title: Field zones
weight: 1
---

Apple splits the fields on a pass across five zones. Each sits in a different spot and gets its own typography. Pick the zone that matches how visible the information needs to be. See Apple's [PassKit Programming Guide](https://developer.apple.com/library/archive/documentation/UserExperience/Conceptual/PassKit_PG/Creating.html) for the design rationale.

- Header fields sit at the top right. They stay visible when passes are stacked in Wallet, so use them for a flight number or balance. Up to three per pass.
- Primary fields are the prominent ones on the front. Use them for origin and destination, or the event name. Up to three, or two on a boarding pass.
- Secondary fields sit below the primary fields at a smaller size. Use them for the next layer of information. Up to four.
- Auxiliary fields sit below secondary fields. Use them for a seat number or gate. Up to four, or five on boarding passes.
- Back fields sit behind the info button. They support line breaks, URLs, and phone numbers, which Wallet turns into links. Use them for terms, customer service, or refund policies.

## The add methods

Use `add_field()` with a `FieldType` to choose the zone. The label defaults to a title-cased version of the key. For more control, use `field()` with a `FieldContent`:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldContent, FieldType, DateType};

let builder = ApplePassBuilder::event_ticket()
    .add_field(FieldType::Header, "doors", "18:30")
    .field(FieldType::Primary,
        FieldContent::new("event").value("Beatles Live at Shea").label("Event"))
    .field(FieldType::Auxiliary,
        FieldContent::new("gate").value("D68").change_message("Your gate has changed to :value"))
    .field(FieldType::Secondary,
        FieldContent::new("starts").value("2026-08-15T20:00:00-04:00")
            .date_style(DateType::Short).relative(true))
    .add_field(FieldType::Back, "terms", "Bring photo identification.");
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["eventTicket"]["auxiliaryFields"][0]["changeMessage"], "Your gate has changed to %@");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

The key is a free-form identifier you pick. Keep it unique unless you deliberately repeat a field across classic and poster layouts. You'll reference it when updating the field later.

`change_message()` is the notification the device shows when the value changes. Use `:value` for the new value. The builder converts it to Apple's `%@` placeholder.

`date_style()` and `time_style()` take `DateType` and `TimeStyleType` values. The styles are `None`, `Short`, `Medium`, `Long`, and `Full`. Combine them with `relative(true)` to render dates such as "in 2 hours".

## Poster zones

Apple's poster layout for generic passes has its own zones. Use `poster_field()` with `PosterFieldType::Header`, `Primary`, `Footer`, or `Back` and a `FieldContent`.

The footer has no classic equivalent, and there are no poster secondary or auxiliary zones. These fields live in their own block, so a key in both layouts is stored twice. See [Generic](../available-pass-types/generic.md) for why you usually want both.

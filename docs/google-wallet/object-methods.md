---
title: Object methods
weight: 2
---

`GooglePassBuilder` handles the parts of a pass specific to one user. Shared logos, colors, event names, and venues belong on the [Class](pass-classes.md).

## Referencing the Class

Every Google Object points to a Class. Call `set_class()` with the suffix you used when declaring it:

```rust
use spatie_mobile_pass::google::{GooglePassBuilder, PassKind};

let ticket = GooglePassBuilder::new(PassKind::EventTicket, "3388000000022000000")
    .set_class("beatles-shea-1965")
    .set_attendee_name("John Lennon")
    .set_section("Floor A")
    .set_row("12")
    .set_seat("24");

let content = ticket.compile()?;
# assert_eq!(content.google_class_id, "3388000000022000000.beatles-shea-1965");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

Compiling or saving without a Class returns `google::Error::InvalidPass`. `compile()` validates locally. `save(&client).await` sends the Object to Google and returns `GooglePassContent`. Use `save_google(&builder).await` when you also want a stored `MobilePass`.

## Hero images

Call `set_hero_image_url()` on an Object builder to set artwork for a single pass.

Event tickets, boarding passes, loyalty cards, and offers fall back to the Class image when the Object has none. Generic passes have no Class-level hero image.

The URL must be public HTTPS, like every other [Google image](hosting-images.md).

## Object IDs

Each Object has a unique ID. The builder generates a stable UUID suffix when constructed. Use `set_object_suffix("ticket-42")` to align it with your own identifiers.

The full ID is `{issuer-id}.{suffix}`. Reuse the builder or provide your own suffix when retrying issuance so you don't accidentally create a second Object.

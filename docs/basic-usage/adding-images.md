---
title: Adding images
weight: 3
---

Apple and Google Wallet want artwork in different shapes. Apple bundles files inside a signed `.pkpass`. Google fetches images from public URLs.

## Apple

Every Apple pass can have a logo in the top-left corner and an icon for notifications and email attachments. Boarding passes can also have a footer above the barcode.

Create an `Image` from a local path and add it to an image slot:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Image, ImageType};

fn with_artwork(logo_path: &str, icon_path: &str) -> spatie_mobile_pass::apple::Result<ApplePassBuilder> {
    Ok(ApplePassBuilder::event_ticket()
        .image(ImageType::Logo, Image::new(logo_path, None, None)?)
        .image(ImageType::Icon, Image::new(icon_path, None, None)?))
}
# let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/apple/icon.png");
# assert_eq!(with_artwork(path, path)?.images.len(), 2);
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Other slots are `Strip`, `Thumbnail`, `Background`, `Artwork`, `VenueMap`, `Footer`, and `PersonalizationLogo`. The background sits behind an event ticket. Artwork is the full poster behind event-ticket or generic poster layouts.

When using `use_poster_layout()` or generic poster fields, set artwork too. A poster pass without it won't render as intended. `VenueMap` is shown in the event guide panel. See [Event ticket](../available-pass-types/event-ticket.md) for its other requirements.

Apple renders passes at 1x, 2x, and 3x density. `Image::new()` takes the 1x path and optional 2x and 3x paths as `Option<String>`. The constructor checks that each supplied path exists. Missing paths return an error immediately.

Use `Image::remote(url, x2_url, x3_url)` for remote images. The application integration fetches these when generating a stored pass. A standalone builder needs an application-owned `ImageResolver` with `generate_with()` to resolve remote URLs. Only accept trusted image URLs.

### Recommended dimensions

These are 1x sizes. Double them for 2x and triple them for 3x.

| Image | 1x size in points | Notes |
| --- | --- | --- |
| Icon | 29 × 29 | Notifications and attachments. Include this at minimum. |
| Logo | Up to 160 × 50 | Top-left of the pass. |
| Thumbnail | Up to 90 × 90 | Beside primary fields on event tickets and generic passes. |
| Strip | 375 × 123 for coupons, 375 × 98 for event tickets | Behind primary fields. |
| Background | 180 × 220 | Event tickets, blurred and stretched by Wallet. |
| Artwork | Check Apple's current reference | Poster event tickets and generic passes. |
| Venue map | Check Apple's current reference | Event guide panel. |
| Footer | 286 × 15 | Boarding passes, above the barcode. |

Apple doesn't strictly require every image, but include an icon for Mail and lock-screen presentation. See [Pass Design and Creation](https://developer.apple.com/library/archive/documentation/UserExperience/Conceptual/PassKit_PG/Creating.html) for exact density and style requirements.

## Google

Google fetches publicly reachable HTTPS images. Set shared artwork on the Class:

```rust
use spatie_mobile_pass::google::{GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::EventTicket, "3388000000022000000", "beatles-shea-1965")
    .set_event_name("Beatles Live at Shea")
    .set_logo_url("https://cdn.example.com/beatles-logo.png")
    .set_hero_image_url("https://cdn.example.com/beatles-hero.png");
# assert!(class.compile()?["logo"]["sourceUri"]["uri"].is_string());
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

Use `set_program_logo_url()` for loyalty programs. Event tickets, flights, and offers use `set_logo_url()`.

Each Object builder also has `set_hero_image_url()`. It overrides the Class image for event tickets, flights, loyalty cards, and offers. Generic passes have no Class-level hero image, so set it on the Object.

Google caches fetched images. Use a new URL or a cache-busting query string when replacing image contents.

### Recommended dimensions

| Image | Recommended size in pixels | Notes |
| --- | --- | --- |
| Logo | 660 × 660 minimum | Masked into a circle. Keep important content away from the edge. |
| Wide logo | 1280 × 400 | For rectangular logos. |
| Hero image | 1032 × 336 | Full-width banner, about 3:1 or wider. |
| Full-width image | 1860 wide | Variable height, for generic pass artwork. |
| Above/below-barcode strip | 1600 × 80 | Thin strip around the barcode. |

Google's [Brand guidelines](https://developers.google.com/wallet/generic/resources/brand-guidelines) carry the full reference and per-type constraints.

## Background colors

On Apple, call `background_color(Color::from_hex("#1d72b8")?)`. On a Google Class, call `set_background_color("#1d72b8")`. Both are useful when you aren't using a background image.

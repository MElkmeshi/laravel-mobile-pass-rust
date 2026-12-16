---
title: Event ticket
weight: 3
---

Event tickets cover concerts, festivals, sports events, conferences, and anything else where someone shows up at a specific time and place.

## Apple

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldType};

let builder = ApplePassBuilder::event_ticket()
    .organization_name("Fab Four Promotions")
    .serial_number("BTL-SHEA-0042")
    .description("The Beatles at Shea Stadium")
    .add_field(FieldType::Primary, "event", "Beatles Live at Shea")
    .add_field(FieldType::Secondary, "section", "B12")
    .add_field(FieldType::Secondary, "seat", "Row 8, Seat 22");
# let payload = builder.pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["eventTicket"]["secondaryFields"][1]["key"], "seat");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Call `use_poster_layout()` to opt into Apple's poster-style layout. Set an `ImageType::Artwork` image with `image()` as well. Wallet renders it as a full background. Devices that don't support the poster layout fall back to the classic layout.

Apple requires an NFC-enabled pass and approval for your team before this layout appears. Until Apple approves you, Wallet keeps showing the classic layout. Check [Apple's Wallet documentation](https://developer.apple.com/documentation/walletpasses) for current requirements.

The poster layout has its own appearance options:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Color};

let builder = ApplePassBuilder::event_ticket()
    .use_poster_layout()
    .footer_background_color(Color::from_hex("#642c00")?)
    .suppress_header_darkening(true)
    .use_automatic_colors(true);
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["useAutomaticColors"], true);
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

`footer_background_color()` colors the footer behind the barcode. `suppress_header_darkening()` removes Wallet's header darkening. `use_automatic_colors()` lets Wallet calculate foreground and label colors from the image. These options have no effect on the classic layout.

Event tickets can carry venue details for Wallet's event guide panel:

- `venue_name()`, `venue_region_name()`, `venue_room()`
- `venue_location()`, `venue_phone_number()`
- `venue_entrance()`, `venue_entrance_door()`, `venue_entrance_gate()`, `venue_entrance_portal()`
- `venue_open_date()`, `venue_close_date()`, `venue_doors_open_date()`, `venue_gates_open_date()`
- `venue_fan_zone_open_date()`, `venue_box_office_open_date()`, `venue_parking_lots_open_date()`

Attach the venue map with `image(ImageType::VenueMap, image)`. The event guide only appears when the pass is relevant for a date, so call `relevant_date()` too. `venue_location()` uses only latitude and longitude, not the altitude or relevance text on a `Location`.

Event details include `event_name()`, `event_type()`, `event_start_date()`, `event_start_date_info()`, `event_end_date()`, `admission_level()`, `admission_level_abbreviation()`, `attendee_name()`, `additional_ticket_attributes()`, `entrance_description()`, `genre()`, `tailgating_allowed()`, `duration()`, `silence_requested()`, and `seats()`.

For performances, use `performer_names()`, `artist_ids()`, `album_ids()`, and `playlist_ids()`. For sports, use the `away_team_*` and `home_team_*` name, abbreviation, and location methods, plus `league_abbreviation()`, `league_name()`, and `sport_name()`.

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, EventDateInfo, EventType, Seat};

let builder = ApplePassBuilder::event_ticket()
    .event_type(EventType::LivePerformance)
    .event_start_date_info(EventDateInfo {
        time_zone: Some("America/New_York".into()),
        ..EventDateInfo::new("2026-08-19T18:00:00-04:00".parse()?)
    })
    .seats([Seat {
        number: Some("22".into()),
        row: Some("8".into()),
        section: Some("B12".into()),
        aisle: Some("A".into()),
        level: Some("Lower Bowl".into()),
        section_color: Some("rgb(23,187,82)".into()),
        ..Default::default()
    }]);
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["semantics"]["seats"][0]["seatNumber"], "22");
# Ok::<(), Box<dyn std::error::Error>>(())
```

All nine `Seat` properties are optional. Pass several seats to `seats()` when one ticket covers a group.

## Google

Declare the Class once per event, with the venue and shared visuals, then create an Object per ticket:

```rust
use spatie_mobile_pass::google::{BarcodeType, GooglePassBuilder, GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::EventTicket, "3388000000022000000", "beatles-shea-1965")
    .set_issuer_name("Fab Four Promotions")
    .set_event_name("Beatles Live at Shea")
    .set_venue_name("Shea Stadium")
    .set_venue_address("126th Street & Roosevelt Avenue, Flushing, NY")
    .set_start_date("1965-08-15T20:00:00-04:00".parse()?)
    .set_logo_url("https://cdn.example.com/beatles-logo.png");

let ticket = GooglePassBuilder::new(PassKind::EventTicket, "3388000000022000000")
    .set_class("beatles-shea-1965")
    .set_attendee_name("John Lennon")
    .set_section("B12")
    .set_row("8")
    .set_seat("22")
    .set_barcode(BarcodeType::Qr, "BTL-SHEA-0042", None);
# assert_eq!(class.compile()?["eventName"]["defaultValue"]["value"], "Beatles Live at Shea");
# assert_eq!(ticket.compile()?.google_object_payload["ticketHolderName"], "John Lennon");
# Ok::<(), Box<dyn std::error::Error>>(())
```

These examples compile payloads without sending requests. See [Pass classes](../google-wallet/pass-classes.md) and [Generating your first pass](../basic-usage/generating-your-first-pass.md) to save them.

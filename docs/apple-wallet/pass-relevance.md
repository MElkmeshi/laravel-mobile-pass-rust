---
title: Pass relevance
weight: 3
---

Apple Wallet can surface a pass on the lock screen at the right moment. A boarding pass appears before a flight, a loyalty card when the user reaches a shop, or a concert ticket when the doors open. A date, locations, or both drive this relevance.

Relevance is Apple-only. Google Wallet uses the Class data you provide.

See [Location and Time Relevance](https://developer.apple.com/library/archive/documentation/UserExperience/Conceptual/PassKit_PG/Creating.html#//apple_ref/doc/uid/TP40012195-CH4-SW5) and [`Pass.Relevance`](https://developer.apple.com/documentation/walletpasses/pass/relevance) for Apple's specification.

## A relevant date

`relevant_date()` accepts a `chrono::DateTime<FixedOffset>`. Apple generally starts surfacing the pass a few hours before that moment:

```rust
use spatie_mobile_pass::apple::ApplePassBuilder;

let builder = ApplePassBuilder::event_ticket()
    .relevant_date("2026-08-15T20:00:00-04:00".parse()?);
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert!(payload["relevantDate"].as_str().is_some());
# Ok::<(), Box<dyn std::error::Error>>(())
```

After the event passes, the pass drops out of relevance.

## Multiple relevance windows

Apple deprecated `relevantDate` in favor of `relevantDates`, which supports multiple windows on iOS 18, iPadOS 18, and watchOS 11 or later. Add a moment or an explicit interval:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, RelevantDate};

let builder = ApplePassBuilder::event_ticket()
    .add_relevant_date(RelevantDate::for_date("2026-08-15T20:00:00-04:00".parse()?))
    .add_relevant_date(RelevantDate::for_interval(
        "2026-08-15T18:00:00-04:00".parse()?,
        "2026-08-15T23:00:00-04:00".parse()?,
    ));
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["relevantDates"].as_array().unwrap().len(), 2);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Without an explicit `relevant_date()`, the builder also writes the first window's moment to `relevantDate` for older devices. Calling `relevant_date()` overrides that fallback.

The keys aren't additive. Modern Wallet versions read `relevantDates` and ignore `relevantDate`.

## Locations

Attach physical locations to bring the pass forward when the user is nearby. Latitude and longitude are required. Altitude and lock-screen text are optional:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Location};

let builder = ApplePassBuilder::event_ticket()
    .add_location(Location {
        relevant_text: Some("Welcome to Shea Stadium".into()),
        ..Location::new(40.7559, -73.8456)
    })
    .add_location(Location::new(40.7580, -73.9855));
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["locations"][0]["relevantText"], "Welcome to Shea Stadium");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Apple allows up to ten locations per pass.

## Tuning the radius

Call `max_distance(500)` to set the relevance radius in meters. Pick a radius that matches the venue, larger for an airport and tighter for a coffee shop. Wallet decides when to show the pass.

## Beacons

For indoor precision, use iBeacons. The pass surfaces when a device detects a matching beacon:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Beacon};

let builder = ApplePassBuilder::store_card()
    .add_beacon(Beacon {
        major: Some(12),
        minor: Some(3),
        relevant_text: Some("Welcome to the flagship store".into()),
        ..Beacon::new("f7826da6-4fa2-4e98-8024-bc5b71e0893e")
    });
# let payload = builder.organization_name("Spatie").description("Member card").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["beacons"][0]["major"], 12);
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Apple allows up to ten beacons. Omit `major` and `minor` to match every beacon with that UUID. When several match, Wallet uses the text from the most specific entry.

## Combining them

Relevance works best when the date and location agree. A concert ticket can surface before the show while the user is on the way to the venue, then drop out after the event.

See Apple's [Pass Design and Creation](https://developer.apple.com/library/archive/documentation/UserExperience/Conceptual/PassKit_PG/Creating.html) for the full model.

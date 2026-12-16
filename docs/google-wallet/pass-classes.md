---
title: Pass classes
weight: 1
---

Google Wallet splits a pass into a Class and an Object. The Class is the shared template, such as an event, loyalty program, or flight. Each user's pass is an Object pointing to that Class.

For a Beatles concert, declare the event Class once. Every ticket is an Object pointing at it. A loyalty program works the same way, with one Class for the program and an Object per member.

Apple has no equivalent. Each Apple pass stands on its own.

## Declaring a Class

Create a `GooglePassClass` with a `PassKind`, issuer ID, and unique suffix:

```rust
use spatie_mobile_pass::google::{GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::EventTicket, "3388000000022000000", "beatles-shea-1965")
    .set_issuer_name("Fab Four Promotions")
    .set_event_name("The Beatles | Live at Shea")
    .set_venue_name("Shea Stadium")
    .set_venue_address("126th Street & Roosevelt Avenue, Flushing, NY")
    .set_start_date("1965-08-15T20:00:00-04:00".parse()?)
    .set_logo_url("https://example.com/beatles-logo.png")
    .set_hero_image_url("https://example.com/beatles-hero.png")
    .set_background_color("#1a1a1a");

let payload = class.compile()?;
# assert_eq!(payload["id"], "3388000000022000000.beatles-shea-1965");
# Ok::<(), Box<dyn std::error::Error>>(())
```

This only builds the payload. To save it on Google, resolve the configured client inside your booted application and call `save()`:

```rust,no_run
# async fn save(class: spatie_mobile_pass::google::GooglePassClass) -> laravel::Result<()> {
use spatie_mobile_pass::google::GoogleWalletClient;

let client = laravel::resolve::<GoogleWalletClient>().await?;
class.save(&client).await?;
# Ok(())
# }
```

The suffix is what Objects reference later with `set_class()`. The full ID is `{issuer-id}.{suffix}`. Google stores Classes on its own servers, not in your database. Saving an existing Class patches it and sets its review status to `UNDER_REVIEW`.

## Fetching classes back

Find a Class by suffix or list the Classes of one kind for your issuer:

```rust,no_run
# async fn fetch() -> laravel::Result<()> {
use spatie_mobile_pass::{Config, google::{GooglePassClass, GoogleWalletClient, PassKind}};

let client = laravel::resolve::<GoogleWalletClient>().await?;
let config = laravel::config();
let issuer = &config.section::<Config>().google_issuer_id;
let class = GooglePassClass::find(&client, PassKind::EventTicket, issuer, "beatles-shea-1965").await?;
let classes = GooglePassClass::all(&client, PassKind::EventTicket, issuer).await?;
# let _ = (class, classes);
# Ok(())
# }
```

`find()` returns `None` for a 404 and returns an error for other failures. Hydrated Classes preserve Google's fields, modules, and translations. Inspect them with `fields()`.

## Adding locations, links, and modules

Every Class kind supports locations, links, text modules, and image modules:

```rust
use spatie_mobile_pass::google::{GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::EventTicket, "3388000000022000000", "beatles-shea-1965")
    .set_event_name("The Beatles | Live at Shea")
    .add_location(40.7569, -73.8458)
    .add_link("https://fabfour.example.com", Some("Official site"))
    .add_link("tel:+15551234567", None)
    .add_text_module("Doors", "Doors open at 18:30", None)
    .add_image_module("https://example.com/seating-chart.png", Some("seating"));
# assert_eq!(class.compile()?["linksModuleData"]["uris"].as_array().unwrap().len(), 2);
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

Repeat the methods to append entries. Image modules need hosted HTTPS URLs. Use `fields()` to inspect hydrated `locations`, `linksModuleData`, `textModulesData`, and `imageModulesData` values.

## Retiring a class

Google doesn't provide a hard delete for Classes. Call `retire(&client).await` to set `reviewStatus` to `REJECTED`. Passes already issued against the Class keep working.

## Available Class kinds

`PassKind` has `EventTicket`, `Boarding`, `Loyalty`, `Offer`, and `Generic`. Use the same kind for an Object and its Class.

See [Object methods](object-methods.md) for issuing a per-user pass after declaring its Class.

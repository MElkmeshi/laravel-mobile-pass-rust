---
title: Boarding pass
weight: 2
---

Boarding passes cover flights, trains, buses, and boats. Apple has `airline()` and `train()` constructors, and `boarding_pass(TransitType)` covers other transport. Google boarding passes are flight-specific.

## Apple

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldType, PersonName, Seat};

let builder = ApplePassBuilder::airline()
    .organization_name("Etihad")
    .serial_number("TICKET-123")
    .description("Etihad flight EY066 boarding pass")
    .departure_airport_code("AUH")
    .destination_airport_code("LHR")
    .passenger_name(PersonName {
        given_name: Some("Paul".into()),
        family_name: Some("McCartney".into()),
        ..Default::default()
    })
    .seats([Seat { number: Some("12A".into()), ..Default::default() }])
    .add_field(FieldType::Primary, "departure", "AUH")
    .add_field(FieldType::Primary, "destination", "LHR");
# let payload = builder.pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["boardingPass"]["transitType"], "PKTransitTypeAir");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

A `Seat` can carry `description`, `identifier`, `number`, `row`, `section`, `seat_type`, `aisle`, `level`, and `section_color`. All are optional. `seats()` accepts an iterator, so you can provide more than one seat.

For trains, use `ApplePassBuilder::train()`. Set `car_number()`, `departure_platform()`, `departure_station_name()`, `destination_platform()`, and `destination_station_name()` as needed.

For buses or boats, select the transit type directly:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, TransitType};

let builder = ApplePassBuilder::boarding_pass(TransitType::Bus);
# assert_eq!(builder.name(), "boarding");
```

`TransitType` has `Air`, `Train`, `Bus`, `Boat`, and `Generic` cases.

Any boarding pass can also carry these general tags:

- `boarding_zone()`, `ticket_fare_class()`, `membership_program_status()`
- `departure_city_name()`, `destination_city_name()`
- `departure_location_time_zone()`, `destination_location_time_zone()`
- `international_documents_are_verified()`, `international_documents_verified_declaration_name()`
- `departure_location_security_programs()`, `destination_location_security_programs()`, and `passenger_eligible_security_programs()`, which accept `TransitSecurityProgram` values
- `lounge_place_ids()`

For airline passes, also use `passenger_airline_ssrs()`, `passenger_information_ssrs()`, `passenger_service_ssrs()`, and `passenger_capabilities()`. The last accepts `PassengerCapability` values.

## Google

Declare the Class once per flight, then create an Object per passenger. These builders compile locally. Call `save(&client).await` to send them to a configured Google issuer.

```rust
use spatie_mobile_pass::google::{GooglePassBuilder, GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::Boarding, "3388000000022000000", "lh123-2026-04-20")
    .set_issuer_name("Lufthansa")
    .set_airline_code("LH")
    .set_flight_number("123")
    .set_origin_airport_code("FRA")
    .set_destination_airport_code("JFK")
    .set_local_scheduled_departure_date_time("2026-04-20T14:30:00+02:00".parse()?)
    .set_logo_url("https://cdn.example.com/lh-logo.png");

let passenger = GooglePassBuilder::new(PassKind::Boarding, "3388000000022000000")
    .set_class("lh123-2026-04-20")
    .set_passenger_name("Paul McCartney")
    .set_seat_number("12A")
    .set_confirmation_code("ABC123");
# assert_eq!(class.compile()?["flightHeader"]["flightNumber"], "123");
# assert_eq!(passenger.compile()?.google_object_payload["passengerName"], "Paul McCartney");
# Ok::<(), Box<dyn std::error::Error>>(())
```

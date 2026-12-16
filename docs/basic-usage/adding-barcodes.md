---
title: Adding barcodes
weight: 4
---

Barcodes are the scannable part of a pass, such as a QR code at a festival gate or a PDF417 on a boarding pass. Each platform exposes a `BarcodeType` enum with `Qr`, `Pdf417`, `Aztec`, `Code128`, `Code39`, `Codabar`, and `Ean13`. Pick the format your scanners expect.

Apple also documents Interleaved 2 of 5. It isn't included here because Google's `ITF_14` is a narrower GTIN format, not the same symbology.

## Apple

Use `barcode()` to replace the barcode list. `Barcode::alt_text()` sets the human-readable fallback:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Barcode, BarcodeType};

let builder = ApplePassBuilder::event_ticket()
    .barcode(Barcode::new(BarcodeType::Qr, "TICKET-12345")
        .alt_text("Show this at the gate"));
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["barcode"]["altText"], "Show this at the gate");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

The builder writes both the current `barcodes` list and the deprecated singular `barcode` for older devices.

The list is ordered. Wallet renders the first format the device supports. Use `add_barcode()` for a preferred format followed by a fallback:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, Barcode, BarcodeType};

let builder = ApplePassBuilder::event_ticket()
    .add_barcode(Barcode::new(BarcodeType::Pdf417, "TICKET-12345"))
    .add_barcode(Barcode::new(BarcodeType::Qr, "TICKET-12345"));
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["barcodes"].as_array().unwrap().len(), 2);
# assert_eq!(payload["barcode"]["format"], "PKBarcodeFormatQR");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

The last entry also becomes the legacy singular barcode. Calling `barcode()` replaces the whole list again.

## Google

Call `set_barcode()` with Google's `BarcodeType` and optional alternate text:

```rust
use spatie_mobile_pass::google::{BarcodeType, GooglePassBuilder, PassKind};

let ticket = GooglePassBuilder::new(PassKind::EventTicket, "3388000000022000000")
    .set_class("beatles-shea-1965")
    .set_barcode(BarcodeType::Qr, "TICKET-12345", Some("Show this at the gate"));
# assert_eq!(ticket.compile()?.google_object_payload["barcode"]["type"], "QR_CODE");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

The builder uses Google's names, such as `QR_CODE`, `PDF_417`, and `CODE_128`, in the payload.

---
title: Hosting pass images
weight: 3
---

Google Wallet expects pass images to live at public HTTPS URLs. Google fetches each image itself. It doesn't accept uploaded bytes like Apple's `.pkpass` format.

## Pass a public URL

If your images already live on a CDN, S3 bucket, or other public host, give the Class their URLs:

```rust
use spatie_mobile_pass::google::{GooglePassClass, PassKind};

let class = GooglePassClass::new(PassKind::EventTicket, "3388000000022000000", "beatles-shea-1965")
    .set_event_name("Beatles Live at Shea")
    .set_logo_url("https://cdn.example.com/beatles-logo.png")
    .set_hero_image_url("https://cdn.example.com/beatles-hero.png");
# assert_eq!(class.compile()?["heroImage"]["sourceUri"]["uri"], "https://cdn.example.com/beatles-hero.png");
# Ok::<(), spatie_mobile_pass::google::Error>(())
```

The setters use `Image::from_url()` to produce Google's image structure. This is the simplest option for most applications.

## Use a local file

Upload the file to a public host first, then pass its HTTPS URL. This package doesn't publish local images or register a hosted-image route for Google.

An object-level hero image also needs a URL. A filesystem path isn't a URL Google can fetch. A small S3 bucket or Cloudflare R2 bucket with a public domain works well for this.

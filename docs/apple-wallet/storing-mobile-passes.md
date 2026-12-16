---
title: Storing mobile passes
weight: 6
---

Most of the time you don't need to store the `.pkpass` file yourself. The package generates it when the user downloads it.

This page is Apple-only. Google passes aren't files. They live on Google's servers, and users reach them through save URLs.

To keep a copy of a stored Apple pass, generate its signed bytes and write them to disk. This needs your booted application, database, and signing credentials:

```rust,no_run
# async fn store(mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
let bytes = mobile_pass.generate().await?;
std::fs::write("path/to/store/pass.pkpass", bytes)?;
# Ok(())
# }
```

## Generating a mobile pass without a model

Call `generate()` directly on an Apple builder with a signing identity. You must supply the required metadata yourself when not using the application integration:

```rust,no_run
use spatie_mobile_pass::apple::{ApplePassBuilder, SigningIdentity};

let identity = SigningIdentity::from_file("path/to/certificate.p12", "certificate-password")?
    .with_chain_pem(&std::fs::read("path/to/wwdr.pem")?)?;

let bytes = ApplePassBuilder::airline()
    .organization_name("My organization")
    .description("Flight boarding pass")
    .pass_type_identifier("pass.be.spatie")
    .team_identifier("YOUR_TEAM_ID")
    .generate(&identity)?;

std::fs::write("path/to/store/pass.pkpass", bytes)?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

This skips creating a `MobilePass` model. Without a stored pass and its registrations, you can't use the package's normal update flow.

---
title: Delivering passes to users
weight: 2
---

Once a `MobilePass` exists, you can deliver it through a controller, a button, a QR code, or an email. The model selects the right URL or response for its platform.

## Generating a URL

Call `add_to_wallet_url()` to get a shareable link:

```rust,no_run
# async fn link(mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
let url = mobile_pass.add_to_wallet_url().await?;
# let _ = url;
# Ok(())
# }
```

For Apple, it's a signed download URL serving a `.pkpass` file. For Google, it's a `pay.google.com` save URL signed with your issuer credentials.

Use that URL in an "Add to Wallet" link on your checkout confirmation page. Escape it through your template engine rather than concatenating untrusted HTML.

## Returning a response from a controller

Use the model's `to_response()` method from a handler:

```rust,no_run
use laravel::http::Response;
use spatie_mobile_pass::MobilePass;

async fn add_to_wallet(mobile_pass: MobilePass) -> laravel::Result<Response> {
    mobile_pass.to_response().await
}
```

Apple passes become downloads, and Google passes become redirects to Google's save page. Use `add_to_wallet_url()` when you only need the link.

## As a QR code

Encode the result of `add_to_wallet_url().await` with your preferred QR-code library. This works for printed confirmations or a second screen. Scanning the code opens the same download or save flow as a button.

## As an email attachment

Apple passes can be attached as `.pkpass` files. Generate a native Laravel attachment with the model:

```rust,no_run
# async fn attachment(mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
let attachment = mobile_pass.to_mail_attachment().await?;
# let _ = attachment;
# Ok(())
# }
```

Add the attachment to your application's mailable. It uses `application/vnd.apple.pkpass`, which Mail on iPhone recognizes. `download_name` controls the filename. See [Apple-specific methods](../apple-wallet/apple-specific-methods.md).

Google passes aren't files. Include their save URL in the email body instead.

## Giving the Apple URL an expiration

The default Apple link is signed without an expiration date, since users may open it days later on a new device. If you need a time limit, have your application generate a temporary signed URL for the download handler using Laravel's URL signing helpers. Don't add an `expires` query parameter after signing, since that invalidates the signature.

For broader changes to pass delivery or persistence, see [Customizing models](../advanced-usage/customizing-models.md).

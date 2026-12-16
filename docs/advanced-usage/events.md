---
title: Events
weight: 5
---

The package dispatches native Laravel events during the pass lifecycle, so your app can react without replacing wallet actions.

## MobilePassAdded

`spatie_mobile_pass::events::MobilePassAdded` fires when a user adds a pass:

- Apple emits it for each new device/pass registration. Registering the same pair again refreshes the push token without emitting another event.
- Google emits it for a verified `save` callback.

The `pass` field carries the `MobilePass`. Read `pass.platform`, `pass.is_apple()`, or `pass.is_google()` to branch by platform:

```rust
use laravel::event::{Event, listener};
use spatie_mobile_pass::events::MobilePassAdded;

#[listener]
async fn track_install(event: Event<MobilePassAdded>) {
    eprintln!("Pass {} added to {:?}", event.pass.id, event.pass.platform);
}
```

For Apple registration details, resolve `dyn PassStore` and call `registrations(event.pass.id).await`.

## MobilePassRemoved

`MobilePassRemoved` carries the same `pass` field. Apple emits it once for each deleted device registration. Google emits it for a verified `del` callback, stored as a `remove` event.

A user can keep an Apple pass on other devices after removing it from one. Don't interpret one removal event as proof that the pass is gone everywhere. Check the current registration set if that distinction matters.

## AppleMobilePassLogsReceived

Apple posts diagnostics to `/passkit/v1/log`. The package emits `AppleMobilePassLogsReceived` with a `logs: Vec<String>` field. Treat these messages as untrusted device input when forwarding them to your log service.

There is no corresponding Google error-log callback.

## PassPersonalized

`PassPersonalized` fires after a successful Apple enrollment submission. It carries `pass` and `submitted_info`, the JSON submitted by Wallet.

This is the hook for account creation or CRM synchronization. The package doesn't create an account for you. Wallet may retry a submission, so make the listener idempotent. See [Pass personalization](../apple-wallet/pass-personalization.md).

## Registering listeners

Laravel discovers compiled `#[listener]` functions in the application's `app` library crate. Declare your listener module in `src/lib.rs`. If your crate has another name, enable its discovery in your application's `with_events` callback:

```rust,no_run
use laravel::Application;
use spatie_mobile_pass::service_provider;

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .with_events(|events, _| {
        events.discover(env!("CARGO_CRATE_NAME"));
    })
    .create();
```

## Checking whether a pass is currently in the wallet

Use the unified helper inside your booted application:

```rust,no_run
# async fn installed(mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
let installed = mobile_pass.is_currently_in_wallet().await?;
# let _ = installed;
# Ok(())
# }
```

For Apple it checks whether any device registrations remain. For Google it checks whether the latest stored callback is a save.

## Querying the underlying history

Use the native models when you need more than the current state:

```rust,no_run
# async fn history(mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
use spatie_mobile_pass::{PassStore, models::GoogleMobilePassEvent};

let google_saves = GoogleMobilePassEvent::query()
    .filter(GoogleMobilePassEvent::mobile_pass_id.eq(mobile_pass.id))
    .filter(GoogleMobilePassEvent::event_type.eq("save"))
    .get().await?;

let registrations = laravel::resolve::<dyn PassStore>().await?
    .registrations(mobile_pass.id).await?;
# let _ = (google_saves, registrations);
# Ok(())
# }
```

Filter by `event_type.eq("remove")` for Google's removals. Google callback rows retain the verified claims in `raw_payload`.

An empty Apple registration set means no device is currently recorded as having the pass. Devices don't always report removals, so this state can lag behind what the user actually did.

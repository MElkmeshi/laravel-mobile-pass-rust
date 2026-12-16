---
title: Customizing actions
weight: 2
---

The core behavior lives on `WalletActions`. Every method has a default implementation, so you can replace one action without reimplementing the others.

To run your own code before an Apple update push, implement `notify_apple_of_pass_update()` and delegate to `DefaultWalletActions` when you want the normal behavior:

```rust
use async_trait::async_trait;
use spatie_mobile_pass::{DefaultWalletActions, MobilePass, WalletActions};

#[derive(Debug)]
struct CustomWalletActions;

#[async_trait]
impl WalletActions for CustomWalletActions {
    async fn notify_apple_of_pass_update(&self, pass: &MobilePass) -> laravel::Result<()> {
        eprintln!("Pushing update for pass {}", pass.id);
        DefaultWalletActions.notify_apple_of_pass_update(pass).await
    }
}
```

Bind your implementation under the trait contract in the application's container:

```rust,no_run
# use async_trait::async_trait;
# use spatie_mobile_pass::WalletActions;
# #[derive(Debug)] struct CustomWalletActions;
# #[async_trait] impl WalletActions for CustomWalletActions {}
use std::sync::Arc;
use laravel::Application;
use spatie_mobile_pass::service_provider;

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .with_services(|services| {
        services.singleton_as(async |_| {
            Ok(Arc::new(CustomWalletActions) as Arc<dyn WalletActions>)
        });
    })
    .create();
```

Keep the implementation in an application module and import it where you configure services. Application bindings take precedence over the package defaults.

## Available actions

These seven methods can be overridden independently.

### create_google_object

Creates the Google Wallet Object before saving the local pass. The default inserts it through the Wallet REST API and patches it when the identifier already exists. Override it for a different creation workflow.

### register_device

Runs when an Apple device registers a pass after the user adds it to Wallet. It refreshes the device token, creates a registration if needed, and emits `MobilePassAdded` only for a new registration. Override it for audit trails or anti-abuse checks.

### unregister_device

Runs when Apple unregisters a pass. It deletes matching registrations and emits `MobilePassRemoved` for each deleted row. Override it for custom cleanup or soft deletion.

### notify_apple_of_pass_update

Sends an APNs push to every registered device so it fetches the new `.pkpass`. Override it for rate limiting or an alternative transport. The default removes only the stale registration when APNs returns 410.

### notify_google_of_pass_update

PATCHes the stored Object payload through Google's Wallet REST API. Google distributes the change to devices. Override it for telemetry or additional fields.

### personalize

Signs the token from Apple's enrollment submission, records it on `AppleMobilePassPersonalization`, and emits `PassPersonalized`. Override it for extra validation or a different enrollment workflow.

### handle_google_callback

Receives claims after ECv2SigningOnly verification. It finds the pass by `objectId`, stores a `GoogleMobilePassEvent`, and emits `MobilePassAdded` or `MobilePassRemoved` for recognized events. Signature verification happens before this method.

## Which action to override

For side effects such as analytics or email, prefer [Events](events.md). Override an action when you need to change the operation itself or its transport. Use [PassStore](customizing-models.md) for persistence changes without replacing the action workflow.

`UpdateDispatcher` is a separate container contract for changing how `PushPassUpdateJob` is dispatched. Override it when you need a different queue policy rather than a different wallet action.

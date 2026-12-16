---
title: Customizing models
weight: 3
---

The package uses native Laravel ORM models. To change their persistence behavior, define your own models and implement the relevant `PassStore` operations. Every operation has a default implementation backed by the package models, so you can override only what your application needs.

The models are `MobilePass`, `AppleMobilePassDevice`, `AppleMobilePassRegistration`, `AppleMobilePassPersonalization`, and `GoogleMobilePassEvent`, all available in `spatie_mobile_pass::models`.

`PassStore` covers pass creation and lookup, owner attachment, expiration, content updates, timestamp touches, device registration, personalization, and Google event history. The default `DatabaseStore` implements these operations with the native models. `MobilePass::attach_to()` and `expire()` use the configured store as well.

For example, you can change the owner lookup to omit expired passes:

```rust
use async_trait::async_trait;
use spatie_mobile_pass::{MobilePass, PassStore};

#[derive(Debug)]
struct ActivePassStore;

#[async_trait]
impl PassStore for ActivePassStore {
    async fn for_model(&self, model_type: &str, model_id: i64) -> laravel::Result<Vec<MobilePass>> {
        MobilePass::query()
            .filter(MobilePass::model_type.eq(model_type) & MobilePass::model_id.eq(model_id))
            .filter(MobilePass::expired_at.is_null())
            .order_by(MobilePass::created_at)
            .get().await
    }
}
```

Then bind the store in your application's container:

```rust,no_run
# use async_trait::async_trait;
# use spatie_mobile_pass::PassStore;
# #[derive(Debug)] struct ActivePassStore;
# #[async_trait] impl PassStore for ActivePassStore {}
use std::sync::Arc;
use laravel::Application;
use spatie_mobile_pass::service_provider;

let app = Application::configure()
    .with_providers(|providers| {
        providers.add(service_provider());
    })
    .with_services(|services| {
        services.singleton_as(async |_| Ok(Arc::new(ActivePassStore) as Arc<dyn PassStore>));
    })
    .create();
```

For custom tables, map your records into the package's model values in the store. For soft deletion, override the relevant delete and lookup operations together so callbacks and wallet-state checks agree.

Direct calls to `MobilePass::query()` still use the package model. Use the configured `PassStore` from application workflows that need your custom persistence policy.

If you replace the schema, register `service_provider().without_migrations()` and supply your own migrations. Custom updates must preserve the update-dispatch behavior. Either dispatch the native model event or call your configured `UpdateDispatcher`, but don't do both for the same update.

//! Replace any wallet action by binding an application `WalletActions` implementation.

use crate::{MobilePass, PassStore, events::*};
use async_trait::async_trait;
use serde_json::Value;

/// Default wallet actions.
#[derive(Debug)]
pub struct DefaultWalletActions;

/// Independently overridable registration, update, enrollment, and callback actions.
///
/// Implement only the methods you need to change. The remaining methods retain
/// their default behavior, including use of the application's `PassStore`.
#[async_trait]
pub trait WalletActions: Send + Sync + std::fmt::Debug {
    /// Create or update Google's object before a pass is stored locally.
    async fn create_google_object(
        &self,
        builder: &crate::google::GooglePassBuilder,
    ) -> laravel::Result<crate::google::GooglePassContent> {
        let client = laravel::resolve::<crate::google::GoogleWalletClient>().await?;
        Ok(builder.save(&client).await?)
    }

    /// Register an installation, emitting an event only for a new registration.
    async fn register_device(
        &self,
        pass: &MobilePass,
        device_id: &str,
        push_token: &str,
        pass_type: &str,
    ) -> laravel::Result<bool> {
        let store = laravel::resolve::<dyn PassStore>().await?;
        let created = store
            .register(pass, device_id, push_token, pass_type)
            .await?;
        if created {
            MobilePassAdded { pass: pass.clone() }.dispatch().await?;
        }
        Ok(created)
    }

    /// Unregister an installation and emit removal events only for deleted rows.
    async fn unregister_device(&self, pass: &MobilePass, device_id: &str) -> laravel::Result<()> {
        let store = laravel::resolve::<dyn PassStore>().await?;
        let removed = store.unregister(pass, device_id).await?;
        for _ in 0..removed {
            MobilePassRemoved { pass: pass.clone() }.dispatch().await?;
        }
        Ok(())
    }

    /// Notify each Apple registration, removing only registrations rejected with 410.
    async fn notify_apple_of_pass_update(&self, pass: &MobilePass) -> laravel::Result<()> {
        crate::wallet::notify_apple(pass).await
    }

    /// Patch Google's stored object with the current pass payload.
    async fn notify_google_of_pass_update(&self, pass: &MobilePass) -> laravel::Result<()> {
        crate::wallet::notify_google(pass).await
    }

    /// Sign an enrollment token before recording submitted information.
    async fn personalize(
        &self,
        pass: &MobilePass,
        token: &str,
        info: Value,
    ) -> laravel::Result<Vec<u8>> {
        crate::wallet::personalize(pass, token, info).await
    }

    /// Record an already-verified Google save or deletion callback.
    async fn handle_google_callback(&self, claims: Value) -> laravel::Result<()> {
        let Some(object_id) = claims.get("objectId").and_then(Value::as_str) else {
            return Ok(());
        };
        let kind = match claims.get("eventType").and_then(Value::as_str) {
            Some("save") => "save",
            Some("del") => "remove",
            _ => return Ok(()),
        };
        let store = laravel::resolve::<dyn PassStore>().await?;
        let Some(pass) = store.find_google_object(object_id).await? else {
            return Ok(());
        };
        store.google_event(&pass, kind, claims).await?;
        if kind == "save" {
            return MobilePassAdded { pass }.dispatch().await;
        }
        MobilePassRemoved { pass }.dispatch().await
    }
}

#[async_trait]
impl WalletActions for DefaultWalletActions {}

//! Replace individual persistence operations by binding an application `PassStore`.

use async_trait::async_trait;
use laravel::model::{FoundOrCreated, create, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde_json::Value;

use crate::models::*;

/// Values used to create a persistent pass.
#[derive(Clone, Debug)]
pub struct NewPass {
    /// Public serial, independent of the database UUID.
    pub pass_serial: String,
    /// Vendor style such as `generic` or `storeCard`.
    pub pass_type: String,
    /// Target wallet.
    pub platform: Platform,
    /// Builder identifier retained for custom builders.
    pub builder_name: String,
    /// Vendor content.
    pub content: Value,
    /// Image definitions.
    pub images: Value,
    /// Optional localized strings and images.
    pub locales: Option<Value>,
    /// Optional download name.
    pub download_name: Option<String>,
    /// Optional owning model key.
    pub model_id: Option<i64>,
    /// Optional owning model type.
    pub model_type: Option<String>,
}

/// The default native Laravel models.
#[derive(Clone, Copy, Debug)]
pub struct DatabaseStore;

/// Persistence extension points for every package model.
///
/// Every method defaults to the native Laravel models. Override only the methods
/// needed for an application's custom tables or models, and bind `dyn PassStore`
/// with `singleton_as` in `with_services`.
#[async_trait]
pub trait PassStore: Send + Sync + std::fmt::Debug {
    /// Find a pass by database key.
    async fn find(&self, id: Uuid) -> laravel::Result<Option<MobilePass>> {
        MobilePass::find(id).await
    }

    /// Find a pass by its public serial.
    async fn find_serial(&self, serial: &str) -> laravel::Result<Option<MobilePass>> {
        MobilePass::query()
            .filter(MobilePass::pass_serial.eq(serial))
            .first()
            .await
    }

    /// Find a Google pass by its stored object identifier.
    async fn find_google_object(&self, object_id: &str) -> laravel::Result<Option<MobilePass>> {
        MobilePass::query()
            .filter(MobilePass::platform.eq(Platform::Google))
            .filter(laravel::db::col("content->googleObjectId").eq(object_id))
            .first()
            .await
    }

    /// List passes attached to an application model.
    async fn for_model(&self, model_type: &str, model_id: i64) -> laravel::Result<Vec<MobilePass>> {
        MobilePass::query()
            .filter(MobilePass::model_type.eq(model_type) & MobilePass::model_id.eq(model_id))
            .order_by(MobilePass::created_at)
            .get()
            .await
    }

    /// Create a pass without pushing an update.
    async fn create(&self, pass: NewPass) -> laravel::Result<MobilePass> {
        create!(MobilePass {
            pass_serial: pass.pass_serial,
            pass_type: pass.pass_type,
            platform: pass.platform,
            builder_name: pass.builder_name,
            content: pass.content,
            images: pass.images,
            locales: pass.locales,
            download_name: pass.download_name,
            model_id: pass.model_id,
            model_type: pass.model_type,
        })
        .await
    }

    /// Persist updated vendor content. Native model events dispatch the update job.
    async fn update(
        &self,
        pass: &mut MobilePass,
        content: Value,
        images: Value,
        locales: Option<Value>,
    ) -> laravel::Result<()> {
        update!(pass {
            content,
            images,
            locales
        })
        .await?;
        Ok(())
    }

    /// Persist expiration through the application's model and its update events.
    async fn expire(
        &self,
        pass: &mut MobilePass,
        content: Value,
        expired_at: Timestamp,
    ) -> laravel::Result<()> {
        update!(pass {
            content,
            expired_at
        })
        .await?;
        Ok(())
    }

    /// Associate an existing pass with an application model.
    async fn attach(
        &self,
        pass: &mut MobilePass,
        model_type: &str,
        model_id: i64,
    ) -> laravel::Result<()> {
        update!(pass {
            model_type,
            model_id
        })
        .await?;
        Ok(())
    }

    /// Touch a pass after personalization so registered devices poll it again.
    async fn touch(&self, pass: &mut MobilePass) -> laravel::Result<()> {
        update!(pass {
            updated_at: laravel::now()
        })
        .await?;
        Ok(())
    }

    /// Insert a registration once, and always refresh the device's push token.
    /// Returns whether the registration was new.
    async fn register(
        &self,
        pass: &MobilePass,
        device_id: &str,
        push_token: &str,
        pass_type: &str,
    ) -> laravel::Result<bool> {
        AppleMobilePassDevice::update_or_create(
            AppleMobilePassDevice::id.eq(device_id),
            create!(AppleMobilePassDevice { push_token, .. }),
        )
        .await?;
        let registration = AppleMobilePassRegistration::first_or_create(
            AppleMobilePassRegistration::device_id.eq(device_id)
                & AppleMobilePassRegistration::mobile_pass_id.eq(pass.id),
            create!(AppleMobilePassRegistration {
                pass_type_id: pass_type,
                ..
            }),
        )
        .found_or_created()
        .await?;
        Ok(matches!(registration, FoundOrCreated::Created(_)))
    }

    /// Remove a device's registration and return how many were removed.
    async fn unregister(&self, pass: &MobilePass, device_id: &str) -> laravel::Result<u64> {
        AppleMobilePassRegistration::query()
            .filter(
                AppleMobilePassRegistration::mobile_pass_id.eq(pass.id)
                    & AppleMobilePassRegistration::device_id.eq(device_id),
            )
            .delete()
            .await
    }

    /// Device registrations for an individual pass.
    async fn registrations(
        &self,
        pass_id: Uuid,
    ) -> laravel::Result<Vec<AppleMobilePassRegistration>> {
        AppleMobilePassRegistration::query()
            .filter(AppleMobilePassRegistration::mobile_pass_id.eq(pass_id))
            .get()
            .await
    }

    /// Find a device for push delivery.
    async fn device(&self, device_id: &str) -> laravel::Result<Option<AppleMobilePassDevice>> {
        AppleMobilePassDevice::find(device_id).await
    }

    /// Remove an invalid APNs registration, leaving the device's other passes intact.
    async fn remove_registration(
        &self,
        registration: AppleMobilePassRegistration,
    ) -> laravel::Result<()> {
        registration.delete().await?;
        Ok(())
    }

    /// Updated passes registered to a device and pass type.
    async fn updated_passes(
        &self,
        device_id: &str,
        pass_type: &str,
        since: Option<Timestamp>,
    ) -> laravel::Result<Vec<MobilePass>> {
        let registrations = AppleMobilePassRegistration::query()
            .filter(
                AppleMobilePassRegistration::device_id.eq(device_id)
                    & AppleMobilePassRegistration::pass_type_id.eq(pass_type),
            )
            .get()
            .await?;
        let mut passes = Vec::new();
        for registration in registrations {
            if let Some(pass) = self.find(registration.mobile_pass_id).await?
                && pass.was_updated_after(since)
            {
                passes.push(pass);
            }
        }
        Ok(passes)
    }

    /// Enrollment settings for an Apple pass.
    async fn personalization(
        &self,
        pass_id: Uuid,
    ) -> laravel::Result<Option<AppleMobilePassPersonalization>> {
        AppleMobilePassPersonalization::query()
            .filter(AppleMobilePassPersonalization::mobile_pass_id.eq(pass_id))
            .first()
            .await
    }

    /// Save enrollment requirements without changing a previous submission.
    async fn save_personalization(
        &self,
        pass_id: Uuid,
        description: &str,
        fields: Value,
        terms: Option<String>,
    ) -> laravel::Result<()> {
        AppleMobilePassPersonalization::update_or_create(
            AppleMobilePassPersonalization::mobile_pass_id.eq(pass_id),
            create!(AppleMobilePassPersonalization {
                description,
                required_fields: fields,
                terms_and_conditions: terms,
                ..
            }),
        )
        .await?;
        Ok(())
    }

    /// Record a signed enrollment submission.
    async fn personalized(
        &self,
        record: &mut AppleMobilePassPersonalization,
        token: &str,
        info: Value,
    ) -> laravel::Result<()> {
        update!(record {
            personalization_token: token,
            submitted_info: info,
            personalized_at: laravel::now()
        })
        .await?;
        Ok(())
    }

    /// Save a verified Google callback.
    async fn google_event(
        &self,
        pass: &MobilePass,
        kind: &str,
        claims: Value,
    ) -> laravel::Result<()> {
        create!(GoogleMobilePassEvent {
            mobile_pass_id: pass.id,
            event_type: kind,
            received_at: laravel::now(),
            raw_payload: claims,
        })
        .await?;
        Ok(())
    }

    /// Current wallet installation state.
    async fn is_in_wallet(&self, pass: &MobilePass) -> laravel::Result<bool> {
        if pass.is_apple() {
            return Ok(!self.registrations(pass.id).await?.is_empty());
        }
        let latest = GoogleMobilePassEvent::query()
            .filter(GoogleMobilePassEvent::mobile_pass_id.eq(pass.id))
            .order_by(GoogleMobilePassEvent::received_at.desc())
            .order_by(GoogleMobilePassEvent::id.desc())
            .first()
            .await?;
        Ok(latest.is_some_and(|event| event.event_type == "save"))
    }
}

#[async_trait]
impl PassStore for DatabaseStore {}

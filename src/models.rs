//! Persistent wallet records using the PHP package's table and column names.

use laravel::model::model;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The wallet that owns a pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    /// Apple Wallet.
    Apple,
    /// Google Wallet.
    Google,
}

/// A stored pass that may belong to an application model.
#[model]
pub struct MobilePass {
    /// Database identifier, separate from the public serial.
    pub id: Uuid,
    /// Public identifier used by Wallet.
    pub pass_serial: String,
    /// Pass style, such as `generic` or `boardingPass`.
    #[column("type")]
    pub pass_type: String,
    /// Target wallet.
    pub platform: Platform,
    /// Builder used when hydrating the pass.
    pub builder_name: String,
    /// Vendor payload, preserving unknown fields.
    pub content: Value,
    /// Stored image names and encoded bytes or paths.
    pub images: Value,
    /// Localized strings and images.
    pub locales: Option<Value>,
    /// Download filename without the extension.
    pub download_name: Option<String>,
    /// Optional application's polymorphic model key.
    pub model_id: Option<i64>,
    /// Optional application's polymorphic model type.
    pub model_type: Option<String>,
    /// Explicit expiration time.
    pub expired_at: Option<Timestamp>,
    /// Creation time.
    pub created_at: Timestamp,
    /// Latest update time.
    pub updated_at: Timestamp,
}

impl MobilePass {
    /// Whether this is an Apple pass.
    pub fn is_apple(&self) -> bool {
        self.platform == Platform::Apple
    }

    /// Whether this is a Google pass.
    pub fn is_google(&self) -> bool {
        self.platform == Platform::Google
    }

    /// Mark this pass expired and dispatch its update through the configured job.
    pub async fn expire(&mut self) -> laravel::Result<()> {
        let mut content = self.content.clone();
        let now = laravel::now();
        match self.platform {
            Platform::Apple => {
                content["voided"] = Value::Bool(true);
                content["expirationDate"] = Value::String(now.timestamp().to_string());
            }
            Platform::Google => content["googleObjectPayload"]["state"] = "EXPIRED".into(),
        }
        laravel::resolve::<dyn crate::PassStore>()
            .await?
            .expire(self, content, now.into())
            .await
    }

    /// Attach this pass to an application's polymorphic model.
    pub async fn attach_to(&mut self, model_type: &str, model_id: i64) -> laravel::Result<()> {
        laravel::resolve::<dyn crate::PassStore>()
            .await?
            .attach(self, model_type, model_id)
            .await
    }

    /// Whether the record changed after the supplied polling time.
    pub fn was_updated_after(&self, since: Option<Timestamp>) -> bool {
        since.is_none_or(|since| self.updated_at > since)
    }
}

/// A device that receives Apple push notifications.
#[model]
pub struct AppleMobilePassDevice {
    /// Apple's opaque device library identifier.
    pub id: String,
    /// Current APNs push token.
    pub push_token: String,
    /// Creation time.
    pub created_at: Timestamp,
    /// Update time.
    pub updated_at: Timestamp,
}

/// An Apple pass installed on a device.
#[model]
pub struct AppleMobilePassRegistration {
    /// Registration identifier.
    pub id: Uuid,
    /// Device library identifier.
    pub device_id: String,
    /// Pass type identifier.
    pub pass_type_id: String,
    /// Owning pass identifier.
    pub mobile_pass_id: Uuid,
    /// Creation time.
    pub created_at: Timestamp,
    /// Update time.
    pub updated_at: Timestamp,
}

/// Enrollment requirements and a customer's submitted personalization information.
#[model]
pub struct AppleMobilePassPersonalization {
    /// Personalization record identifier.
    pub id: Uuid,
    /// Owning pass identifier.
    pub mobile_pass_id: Uuid,
    /// Enrollment description.
    pub description: String,
    /// Apple personalization field names.
    pub required_fields: Value,
    /// Optional enrollment terms.
    pub terms_and_conditions: Option<String>,
    /// Token most recently signed for Wallet.
    pub personalization_token: Option<String>,
    /// Most recent submitted information.
    pub submitted_info: Option<Value>,
    /// Time of the most recent enrollment submission.
    pub personalized_at: Option<Timestamp>,
    /// Creation time.
    pub created_at: Timestamp,
    /// Update time.
    pub updated_at: Timestamp,
}

/// A verified Google Wallet save or removal callback.
#[model(table = "mobile_pass_google_events")]
pub struct GoogleMobilePassEvent {
    /// Event identifier.
    pub id: Uuid,
    /// Owning pass identifier.
    pub mobile_pass_id: Uuid,
    /// `save` or `remove`.
    pub event_type: String,
    /// Time the callback was received.
    pub received_at: Timestamp,
    /// Verified callback claims.
    pub raw_payload: Option<Value>,
    /// Creation time.
    pub created_at: Timestamp,
    /// Update time.
    pub updated_at: Timestamp,
}

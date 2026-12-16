//! Events emitted after wallet state changes.

use crate::MobilePass;
use laravel::event::Event;
use serde_json::Value;

/// A pass was added to a wallet.
#[derive(Debug, Event)]
pub struct MobilePassAdded {
    /// The installed pass.
    pub pass: MobilePass,
}

/// A pass was removed from a wallet.
#[derive(Debug, Event)]
pub struct MobilePassRemoved {
    /// The removed pass.
    pub pass: MobilePass,
}

/// Apple Wallet submitted enrollment information. Retries may emit this again.
#[derive(Debug, Event)]
pub struct PassPersonalized {
    /// The personalized pass.
    pub pass: MobilePass,
    /// Submitted customer information.
    pub submitted_info: Value,
}

/// Diagnostic messages reported by Apple Wallet.
#[derive(Debug, Event)]
pub struct AppleMobilePassLogsReceived {
    /// Messages supplied by the device.
    pub logs: Vec<String>,
}

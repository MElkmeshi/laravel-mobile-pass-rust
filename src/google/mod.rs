//! Google Wallet builders, REST operations, JWT signing and authenticated callbacks.

mod builders;
mod callback;
mod client;

pub use builders::*;
pub use callback::*;
pub use client::*;

/// A Google Wallet operation failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Credentials are absent or incomplete.
    #[error("invalid Google credentials: {0}")]
    Credentials(&'static str),
    /// A pass does not satisfy the Google payload rules.
    #[error("invalid Google pass field: {0}")]
    InvalidPass(String),
    /// An authenticated callback failed verification.
    #[error("invalid Google callback: {0}")]
    Callback(&'static str),
    /// Google returned an unsuccessful HTTP status.
    #[error("Google Wallet request to {endpoint} failed with status {status}: {body}")]
    Request {
        /// Request endpoint without credentials.
        endpoint: String,
        /// HTTP status code.
        status: u16,
        /// Response body.
        body: String,
    },
    /// A filesystem operation failed.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// JSON encoding or decoding failed.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// Base64 decoding failed.
    #[error(transparent)]
    Base64(#[from] base64::DecodeError),
    /// A cryptographic operation failed.
    #[error(transparent)]
    Crypto(#[from] openssl::error::ErrorStack),
    /// An HTTP transport operation failed.
    #[error(transparent)]
    Http(#[from] reqwest::Error),
}

/// Result returned by Google Wallet operations.
pub type Result<T> = std::result::Result<T, Error>;

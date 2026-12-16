//! Apple Wallet pass values, fluent builders, and signed PKPass archives.
//!
//! Builders keep vendor extensions as JSON values. Image loading is explicit so applications
//! can apply their own network policy when resolving remote image URLs.

mod archive;
mod builder;
mod entities;

pub use archive::*;
pub use builder::*;
pub use entities::*;

/// Errors returned while building, reading, or signing an Apple pass.
#[derive(Debug)]
pub enum Error {
    /// A required property is missing or a property has an invalid type.
    InvalidPass(String),
    /// Personalization cannot be enabled without an NFC payload.
    PersonalizationRequiresNfc,
    /// An image path or archive entry name is unsafe or invalid.
    InvalidAsset(String),
    /// Remote images require an application-provided resolver.
    RemoteImage(String),
    /// The signing identity has no certificate or private key.
    InvalidCertificate(String),
    /// An archive is malformed, incomplete, too large, or has incorrect hashes.
    InvalidArchive(String),
    /// A filesystem operation failed.
    Io(std::io::Error),
    /// JSON could not be parsed or serialized.
    Json(serde_json::Error),
    /// OpenSSL rejected a certificate, signature, or cryptographic operation.
    Crypto(openssl::error::ErrorStack),
    /// A ZIP operation failed.
    Zip(zip::result::ZipError),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidPass(s) => write!(f, "invalid Apple pass: {s}"),
            Self::PersonalizationRequiresNfc => f.write_str("personalization requires NFC"),
            Self::InvalidAsset(s) => write!(f, "invalid pass asset: {s}"),
            Self::RemoteImage(s) => write!(f, "remote image needs a resolver: {s}"),
            Self::InvalidCertificate(s) => write!(f, "invalid signing certificate: {s}"),
            Self::InvalidArchive(s) => write!(f, "invalid PKPass archive: {s}"),
            Self::Io(e) => e.fmt(f),
            Self::Json(e) => e.fmt(f),
            Self::Crypto(e) => e.fmt(f),
            Self::Zip(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Json(e) => Some(e),
            Self::Crypto(e) => Some(e),
            Self::Zip(e) => Some(e),
            _ => None,
        }
    }
}

macro_rules! error_from {
    ($source:ty, $variant:ident) => {
        impl From<$source> for Error {
            fn from(value: $source) -> Self {
                Self::$variant(value)
            }
        }
    };
}
error_from!(std::io::Error, Io);
error_from!(serde_json::Error, Json);
error_from!(openssl::error::ErrorStack, Crypto);
error_from!(zip::result::ZipError, Zip);

/// Result type for Apple Wallet operations.
pub type Result<T> = std::result::Result<T, Error>;

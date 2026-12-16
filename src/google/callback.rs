use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use openssl::{
    hash::MessageDigest,
    nid::Nid,
    pkey::{Id, PKey, Public},
    sign::Verifier,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Error, Result};

/// Google Wallet callback signature protocol.
pub const CALLBACK_PROTOCOL: &str = "ECv2SigningOnly";
const SENDER: &str = "GooglePayPasses";
const ROOT_KEYS_URL: &str = "https://pay.google.com/gp/m/issuer/keys";

/// A Google-published trust root. Obtain these through Google's HTTPS endpoint.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootKey {
    /// Base64 DER SubjectPublicKeyInfo or a PEM public key.
    pub key_value: String,
    /// Protocol this key is authorized to sign.
    pub protocol_version: String,
    /// Expiry as Unix milliseconds, accepting Google's string representation.
    #[serde(default, deserialize_with = "optional_millis")]
    pub key_expiration: Option<i64>,
}

fn optional_millis<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<i64>, D::Error> {
    let value = Option::<Value>::deserialize(deserializer)?;
    value
        .map(|value| {
            millis(&value).ok_or_else(|| serde::de::Error::custom("invalid millisecond timestamp"))
        })
        .transpose()
}

fn millis(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|value| value.parse().ok()))
}

/// A verified callback event used by the persistence integration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallbackEvent {
    /// Pass saved to a user's wallet.
    Save,
    /// Pass removed from a user's wallet.
    Remove,
}

impl CallbackEvent {
    /// PHP-compatible database event value.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Save => "save",
            Self::Remove => "remove",
        }
    }
}

/// Authenticated claims. Instances can only be obtained through signature verification.
#[derive(Clone, Debug)]
pub struct VerifiedCallback {
    claims: Value,
}

impl VerifiedCallback {
    /// Original authenticated JSON, suitable for the raw_payload database column.
    pub fn claims(&self) -> &Value {
        &self.claims
    }
    /// Object to resolve through content.googleObjectId, if supplied.
    pub fn object_id(&self) -> Option<&str> {
        self.claims.get("objectId").and_then(Value::as_str)
    }
    /// Recognized callback action. Unknown actions should be acknowledged but ignored.
    pub fn event(&self) -> Option<CallbackEvent> {
        match self.claims.get("eventType").and_then(Value::as_str) {
            Some("save") => Some(CallbackEvent::Save),
            Some("del") => Some(CallbackEvent::Remove),
            _ => None,
        }
    }
    /// Consume the authenticated claims.
    pub fn into_claims(self) -> Value {
        self.claims
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Envelope {
    protocol_version: String,
    intermediate_signing_key: Intermediate,
    signed_message: String,
    signature: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Intermediate {
    signed_key: String,
    signatures: Vec<String>,
}

/// Verify the entire ECv2 chain against trusted root keys without network access.
/// `now_millis` is a Unix timestamp in milliseconds, not seconds.
/// The recipient is cryptographically bound into the message signature input.
pub fn verify_callback_with_keys(
    body: &[u8],
    issuer_id: &str,
    roots: &[RootKey],
    now_millis: i64,
) -> Result<VerifiedCallback> {
    let envelope = decode_envelope(body, issuer_id)?;
    verify_envelope(&envelope, issuer_id, roots, now_millis)
}

fn decode_envelope(body: &[u8], issuer_id: &str) -> Result<Envelope> {
    if issuer_id.is_empty() {
        return Err(Error::Callback("issuer ID is missing"));
    }
    if body.len() > 1024 * 1024 {
        return Err(Error::Callback("payload is too large"));
    }
    let envelope: Envelope =
        serde_json::from_slice(body).map_err(|_| Error::Callback("invalid signed envelope"))?;
    if envelope.protocol_version != CALLBACK_PROTOCOL {
        return Err(Error::Callback("unsupported protocol version"));
    }
    if envelope.intermediate_signing_key.signed_key.is_empty()
        || envelope.intermediate_signing_key.signatures.is_empty()
        || envelope.signed_message.is_empty()
        || envelope.signature.is_empty()
    {
        return Err(Error::Callback("missing signature or signed content"));
    }
    Ok(envelope)
}

fn verify_envelope(
    envelope: &Envelope,
    issuer_id: &str,
    roots: &[RootKey],
    now: i64,
) -> Result<VerifiedCallback> {
    let intermediate = &envelope.intermediate_signing_key;
    let signed_key_input = length_prefixed(&[SENDER, CALLBACK_PROTOCOL, &intermediate.signed_key])?;
    let valid_root_signature = roots.iter().filter(|key| usable(key, now)).any(|root| {
        intermediate
            .signatures
            .iter()
            .any(|signature| verify_signature(&signed_key_input, signature, &root.key_value))
    });
    if !valid_root_signature {
        return Err(Error::Callback("intermediate signing key signature failed"));
    }
    let key: Value = serde_json::from_str(&intermediate.signed_key)
        .map_err(|_| Error::Callback("invalid signed key JSON"))?;
    let expiration = key
        .get("keyExpiration")
        .and_then(millis)
        .ok_or(Error::Callback("missing intermediate expiry"))?;
    if expiration <= now {
        return Err(Error::Callback("intermediate signing key has expired"));
    }
    let key_value = key
        .get("keyValue")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or(Error::Callback("missing intermediate public key"))?;
    let signed_message_input = length_prefixed(&[
        SENDER,
        issuer_id,
        CALLBACK_PROTOCOL,
        &envelope.signed_message,
    ])?;
    if !verify_signature(&signed_message_input, &envelope.signature, key_value) {
        return Err(Error::Callback("message signature failed"));
    }
    let claims: Value = serde_json::from_str(&envelope.signed_message)
        .map_err(|_| Error::Callback("invalid signed message JSON"))?;
    if !claims.is_object() {
        return Err(Error::Callback("signed message must be a JSON object"));
    }
    // Wallet callbacks do not require these claims, but honor them when supplied.
    if let Some(expiration) = claims.get("messageExpiration")
        && millis(expiration).ok_or(Error::Callback("invalid message expiry"))? <= now
    {
        return Err(Error::Callback("message has expired"));
    }
    if let Some(recipient) = claims.get("recipientId")
        && recipient.as_str() != Some(issuer_id)
    {
        return Err(Error::Callback("wrong message recipient"));
    }
    Ok(VerifiedCallback { claims })
}

fn usable(key: &RootKey, now: i64) -> bool {
    key.protocol_version == CALLBACK_PROTOCOL
        && !key.key_value.is_empty()
        && key.key_expiration.is_none_or(|expiration| expiration > now)
}

fn length_prefixed(parts: &[&str]) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    for part in parts {
        let length =
            u32::try_from(part.len()).map_err(|_| Error::Callback("signed component too long"))?;
        bytes.extend_from_slice(&length.to_le_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    Ok(bytes)
}

fn public_key(encoded: &str) -> Result<PKey<Public>> {
    let key = if encoded.contains("-----BEGIN") {
        PKey::public_key_from_pem(encoded.as_bytes())?
    } else {
        PKey::public_key_from_der(&STANDARD.decode(encoded)?)?
    };
    if key.id() != Id::EC || key.ec_key()?.group().curve_name() != Some(Nid::X9_62_PRIME256V1) {
        return Err(Error::Callback("ECv2 requires a P-256 key"));
    }
    Ok(key)
}

fn verify_signature(message: &[u8], encoded_signature: &str, encoded_key: &str) -> bool {
    let Ok(signature) = STANDARD.decode(encoded_signature) else {
        return false;
    };
    let Ok(key) = public_key(encoded_key) else {
        return false;
    };
    let Ok(mut verifier) = Verifier::new(MessageDigest::sha256(), &key) else {
        return false;
    };
    verifier.update(message).is_ok() && verifier.verify(&signature).unwrap_or(false)
}

#[derive(Debug)]
struct CachedRoots {
    keys: Vec<RootKey>,
    expires: Instant,
}

/// Callback authentication with expiring root-key caching.
/// A signature failure never triggers a network refresh while usable cached keys exist.
#[derive(Clone, Debug)]
pub struct GoogleCallbackVerifier {
    issuer_id: String,
    http: reqwest::Client,
    root_keys_url: String,
    cache: Arc<Mutex<Option<CachedRoots>>>,
}

impl GoogleCallbackVerifier {
    /// Use Google's public signing key endpoint and an initially empty cache.
    pub fn new(issuer_id: impl Into<String>) -> Self {
        Self {
            issuer_id: issuer_id.into(),
            http: reqwest::Client::new(),
            root_keys_url: ROOT_KEYS_URL.into(),
            cache: Arc::new(Mutex::new(None)),
        }
    }
    /// Configure a controlled HTTP transport and trusted key endpoint.
    pub fn with_http(mut self, http: reqwest::Client, root_keys_url: impl Into<String>) -> Self {
        self.http = http;
        self.root_keys_url = root_keys_url.into();
        self
    }
    /// Seed trusted roots, using the same expiry and refresh policy as fetched roots.
    pub fn with_root_keys(self, keys: Vec<RootKey>) -> Result<Self> {
        self.cache_roots(keys, chrono::Utc::now().timestamp_millis())?;
        Ok(self)
    }
    /// Authenticate an incoming request body, fetching roots only on a cache miss.
    pub async fn verify(&self, body: &[u8]) -> Result<VerifiedCallback> {
        let envelope = decode_envelope(body, &self.issuer_id)?;
        let now = chrono::Utc::now().timestamp_millis();
        let cached = self
            .cache
            .lock()
            .map_err(|_| Error::Callback("root cache unavailable"))?
            .as_ref()
            .filter(|cached| {
                cached.expires > Instant::now() && cached.keys.iter().any(|key| usable(key, now))
            })
            .map(|cached| cached.keys.clone());
        let roots = if let Some(keys) = cached {
            keys
        } else {
            let keys = self.fetch_roots().await?;
            self.cache_roots(keys.clone(), chrono::Utc::now().timestamp_millis())?;
            keys
        };
        verify_envelope(
            &envelope,
            &self.issuer_id,
            &roots,
            chrono::Utc::now().timestamp_millis(),
        )
    }
    fn cache_roots(&self, keys: Vec<RootKey>, now: i64) -> Result<()> {
        let earliest = keys
            .iter()
            .filter_map(|key| key.key_expiration)
            .filter(|expiration| *expiration > now)
            .min();
        let ttl = earliest
            .map(|expiration| {
                let seconds = ((expiration - now) / 1000) as u64;
                seconds.min(seconds.saturating_sub(60).max(60))
            })
            .unwrap_or(1800);
        *self
            .cache
            .lock()
            .map_err(|_| Error::Callback("root cache unavailable"))? = Some(CachedRoots {
            keys,
            expires: Instant::now() + Duration::from_secs(ttl),
        });
        Ok(())
    }
    async fn fetch_roots(&self) -> Result<Vec<RootKey>> {
        for attempt in 0..2 {
            if attempt > 0 {
                laravel::task::sleep(Duration::from_millis(200)).await;
            }
            let response = match self
                .http
                .get(&self.root_keys_url)
                .timeout(Duration::from_secs(5))
                .send()
                .await
            {
                Ok(response) => response,
                Err(_) if attempt == 0 => continue,
                Err(_) => return Err(Error::Callback("failed to fetch root keys")),
            };
            if !response.status().is_success() {
                if attempt == 0 {
                    continue;
                }
                return Err(Error::Callback("failed to fetch root keys"));
            }
            let response: Value = response.json().await?;
            let keys = response
                .get("keys")
                .and_then(Value::as_array)
                .ok_or(Error::Callback("missing root keys"))?;
            return Ok(keys
                .iter()
                .filter_map(|key| serde_json::from_value(key.clone()).ok())
                .collect());
        }
        Err(Error::Callback("failed to fetch root keys"))
    }
}

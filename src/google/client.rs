use std::{
    fmt,
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use openssl::{
    hash::MessageDigest,
    pkey::{PKey, Private},
    sign::Signer,
};
use reqwest::{Client, Method, Response};
use serde_json::{Value, json};

use super::{Error, GooglePassContent, Result};

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const SCOPE: &str = "https://www.googleapis.com/auth/wallet_object.issuer";

/// Loaded service account credentials. Debug output never contains key material.
#[derive(Clone)]
pub struct GoogleCredentials {
    issuer_id: String,
    client_email: String,
    key: PKey<Private>,
}

impl fmt::Debug for GoogleCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GoogleCredentials")
            .field("issuer_id", &self.issuer_id)
            .field("client_email", &self.client_email)
            .finish_non_exhaustive()
    }
}

impl GoogleCredentials {
    /// Load raw JSON or base64 JSON, preferring inline contents over a file path.
    pub fn load(
        issuer_id: impl Into<String>,
        inline: Option<&str>,
        path: Option<&Path>,
    ) -> Result<Self> {
        let contents = if let Some(inline) = inline.filter(|value| !value.is_empty()) {
            if inline.trim_start().starts_with('{') {
                inline.as_bytes().to_vec()
            } else {
                STANDARD.decode(inline.trim())?
            }
        } else if let Some(path) = path {
            std::fs::read(path)?
        } else {
            return Err(Error::Credentials("no service account key configured"));
        };
        Self::from_json(issuer_id, &contents)
    }

    /// Load a Google service account JSON document and validate its RSA key.
    pub fn from_json(issuer_id: impl Into<String>, contents: &[u8]) -> Result<Self> {
        let value: Value = serde_json::from_slice(contents)?;
        let email = value
            .get("client_email")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(Error::Credentials("client_email is missing"))?;
        let pem = value
            .get("private_key")
            .and_then(Value::as_str)
            .ok_or(Error::Credentials("private_key is missing"))?;
        let key = PKey::private_key_from_pem(pem.as_bytes())?;
        if key.id() != openssl::pkey::Id::RSA {
            return Err(Error::Credentials("RS256 requires an RSA private key"));
        }
        let issuer_id = issuer_id.into();
        if issuer_id.is_empty() {
            return Err(Error::Credentials("issuer ID is missing"));
        }
        Ok(Self {
            issuer_id,
            client_email: email.into(),
            key,
        })
    }

    /// Configured Wallet issuer identifier.
    pub fn issuer_id(&self) -> &str {
        &self.issuer_id
    }
    /// Service account email used as the JWT issuer.
    pub fn client_email(&self) -> &str {
        &self.client_email
    }
    /// Export the public key for independent JWT verification.
    pub fn public_key_pem(&self) -> Result<Vec<u8>> {
        Ok(self.key.public_key_to_pem()?)
    }
}

#[derive(Clone)]
struct CachedToken {
    value: String,
    expires: Instant,
}

/// RS256 signer with a per-instance access token cache shared by clones.
#[derive(Clone)]
pub struct GoogleJwtSigner {
    credentials: GoogleCredentials,
    origins: Vec<String>,
    http: Client,
    token_url: String,
    token: Arc<Mutex<Option<CachedToken>>>,
}

impl fmt::Debug for GoogleJwtSigner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GoogleJwtSigner")
            .field("credentials", &self.credentials)
            .field("origins", &self.origins)
            .finish_non_exhaustive()
    }
}

impl GoogleJwtSigner {
    /// Construct a signer using Google's token endpoint.
    pub fn new(credentials: GoogleCredentials) -> Self {
        Self {
            credentials,
            origins: Vec::new(),
            http: Client::new(),
            token_url: TOKEN_URL.into(),
            token: Arc::new(Mutex::new(None)),
        }
    }
    /// Configure permitted origins in Save-to-Wallet JWTs.
    pub fn with_origins(mut self, origins: Vec<String>) -> Self {
        self.origins = origins;
        self
    }
    /// Inject an HTTP client and OAuth endpoint for controlled transports or tests.
    pub fn with_http(mut self, http: Client, token_url: impl Into<String>) -> Self {
        self.http = http;
        self.token_url = token_url.into();
        self
    }
    /// Sign Save-to-Wallet claims at the current UTC time.
    pub fn sign_save_url_jwt(&self, payload: &Value) -> Result<String> {
        self.sign_save_url_jwt_at(payload, chrono::Utc::now().timestamp())
    }
    /// Sign Save-to-Wallet claims at an explicit Unix timestamp.
    pub fn sign_save_url_jwt_at(&self, payload: &Value, now: i64) -> Result<String> {
        self.sign(&json!({"iss": self.credentials.client_email, "aud": "google", "typ": "savetowallet", "iat": now, "origins": self.origins, "payload": payload}))
    }
    /// Create the full Google Wallet save URL for a persisted object.
    pub fn save_url(&self, content: &GooglePassContent) -> Result<String> {
        Ok(format!(
            "https://pay.google.com/gp/v/save/{}",
            self.sign_save_url_jwt(&content.save_url_payload()?)?
        ))
    }
    /// Create an OAuth JWT bearer assertion at an explicit Unix timestamp.
    pub fn sign_assertion_jwt_at(&self, now: i64) -> Result<String> {
        self.sign(&json!({"iss": self.credentials.client_email, "scope": SCOPE, "aud": TOKEN_URL, "iat": now, "exp": now + 3600}))
    }
    fn sign(&self, claims: &Value) -> Result<String> {
        let header = URL_SAFE_NO_PAD.encode(br#"{"typ":"JWT","alg":"RS256"}"#);
        let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(claims)?);
        let message = format!("{header}.{payload}");
        let mut signer = Signer::new(MessageDigest::sha256(), &self.credentials.key)?;
        signer.update(message.as_bytes())?;
        Ok(format!(
            "{message}.{}",
            URL_SAFE_NO_PAD.encode(signer.sign_to_vec()?)
        ))
    }
    /// Exchange an assertion for an access token, reusing a cached token until its safety margin.
    pub async fn access_token(&self) -> Result<String> {
        if let Some(token) = self
            .token
            .lock()
            .map_err(|_| Error::Credentials("token cache unavailable"))?
            .as_ref()
            .filter(|token| token.expires > Instant::now())
        {
            return Ok(token.value.clone());
        }
        let assertion = self.sign_assertion_jwt_at(chrono::Utc::now().timestamp())?;
        let response = self
            .http
            .post(&self.token_url)
            .timeout(Duration::from_secs(30))
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"),
                ("assertion", assertion.as_str()),
            ])
            .send()
            .await?;
        let value = parse(response, "OAuth token").await?;
        let token = value
            .get("access_token")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .ok_or(Error::Credentials("OAuth response has no access_token"))?
            .to_string();
        let ttl = value
            .get("expires_in")
            .and_then(Value::as_u64)
            .unwrap_or(3600)
            .saturating_sub(30)
            .max(60);
        *self
            .token
            .lock()
            .map_err(|_| Error::Credentials("token cache unavailable"))? = Some(CachedToken {
            value: token.clone(),
            expires: Instant::now() + Duration::from_secs(ttl),
        });
        Ok(token)
    }
}

#[derive(Clone)]
enum Authorization {
    Signer(GoogleJwtSigner),
    Token(String),
}

/// Async Google Wallet REST client with conflict-to-patch and bounded retries.
#[derive(Clone)]
pub struct GoogleWalletClient {
    http: Client,
    base_url: String,
    authorization: Authorization,
}

impl fmt::Debug for GoogleWalletClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GoogleWalletClient")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

impl GoogleWalletClient {
    /// Create an authenticated client for the Google Wallet API.
    pub fn new(signer: GoogleJwtSigner) -> Self {
        Self {
            http: Client::new(),
            base_url: "https://walletobjects.googleapis.com/walletobjects/v1".into(),
            authorization: Authorization::Signer(signer),
        }
    }
    /// Use an externally managed access token and endpoint.
    pub fn with_access_token(
        http: Client,
        base_url: impl Into<String>,
        token: impl Into<String>,
    ) -> Self {
        Self {
            http,
            base_url: base_url.into(),
            authorization: Authorization::Token(token.into()),
        }
    }
    /// Override the REST endpoint and HTTP transport without changing authentication.
    pub fn with_http(mut self, http: Client, base_url: impl Into<String>) -> Self {
        self.http = http;
        self.base_url = base_url.into();
        self
    }

    /// Insert a class or patch it on HTTP 409.
    pub async fn insert_class(&self, resource: &str, id: &str, payload: &Value) -> Result<Value> {
        self.insert_or_patch(resource, id, payload).await
    }
    /// Insert an object or patch it on HTTP 409.
    pub async fn insert_object(&self, resource: &str, id: &str, payload: &Value) -> Result<Value> {
        self.insert_or_patch(resource, id, payload).await
    }
    /// Patch selected class fields.
    pub async fn patch_class(&self, resource: &str, id: &str, payload: &Value) -> Result<Value> {
        self.patch_object(resource, id, payload).await
    }
    /// Patch selected object fields.
    pub async fn patch_object(&self, resource: &str, id: &str, payload: &Value) -> Result<Value> {
        let endpoint = endpoint(resource, Some(id))?;
        parse(
            self.request(Method::PATCH, &endpoint, Some(payload), &[])
                .await?,
            &endpoint,
        )
        .await
    }
    /// Apply the original stored object payload.
    pub async fn update_content(&self, content: &GooglePassContent) -> Result<Value> {
        self.patch_object(
            content.object_resource()?,
            &content.google_object_id,
            &content.google_object_payload,
        )
        .await
    }
    /// Retrieve a class by full ID.
    pub async fn get_class(&self, resource: &str, id: &str) -> Result<Value> {
        let endpoint = endpoint(resource, Some(id))?;
        parse(
            self.request(Method::GET, &endpoint, None, &[]).await?,
            &endpoint,
        )
        .await
    }
    /// List an issuer's classes. Follows pagination tokens when Google supplies them.
    pub async fn list_classes(&self, resource: &str, issuer_id: &str) -> Result<Vec<Value>> {
        let endpoint = endpoint(resource, None)?;
        let mut resources = Vec::new();
        let mut page_token = String::new();
        loop {
            let mut query = vec![("issuerId", issuer_id)];
            if !page_token.is_empty() {
                query.push(("token", &page_token));
            }
            let value = parse(
                self.request(Method::GET, &endpoint, None, &query).await?,
                &endpoint,
            )
            .await?;
            if let Some(values) = value.get("resources").and_then(Value::as_array) {
                resources.extend(values.iter().cloned());
            }
            let Some(next) = value
                .pointer("/pagination/nextPageToken")
                .and_then(Value::as_str)
                .filter(|token| !token.is_empty())
            else {
                break;
            };
            if next == page_token {
                return Err(Error::InvalidPass(
                    "Google returned a repeated pagination token".into(),
                ));
            }
            page_token = next.to_string();
        }
        Ok(resources)
    }
    async fn insert_or_patch(&self, resource: &str, id: &str, payload: &Value) -> Result<Value> {
        let endpoint = endpoint(resource, None)?;
        let mut body = payload
            .as_object()
            .ok_or_else(|| Error::InvalidPass("payload must be an object".into()))?
            .clone();
        body.entry("id".to_string()).or_insert_with(|| json!(id));
        let response = self
            .request(Method::POST, &endpoint, Some(&Value::Object(body)), &[])
            .await?;
        if response.status() == reqwest::StatusCode::CONFLICT {
            return self.patch_object(resource, id, payload).await;
        }
        parse(response, &endpoint).await
    }
    async fn request(
        &self,
        method: Method,
        endpoint: &str,
        payload: Option<&Value>,
        query: &[(&str, &str)],
    ) -> Result<Response> {
        let token = match &self.authorization {
            Authorization::Signer(signer) => signer.access_token().await?,
            Authorization::Token(token) => token.clone(),
        };
        let url = format!("{}{endpoint}", self.base_url.trim_end_matches('/'));
        for attempt in 0..3 {
            if attempt > 0 {
                laravel::task::sleep(Duration::from_millis(200)).await;
            }
            let mut request = self
                .http
                .request(method.clone(), &url)
                .bearer_auth(&token)
                .header("Accept", "application/json")
                .query(query)
                .timeout(Duration::from_secs(30));
            if let Some(payload) = payload {
                request = request.json(payload);
            }
            match request.send().await {
                Ok(response) if response.status().is_server_error() && attempt < 2 => continue,
                Ok(response) => return Ok(response),
                Err(error)
                    if attempt < 2
                        && (error.is_connect() || error.is_timeout() || error.is_request()) =>
                {
                    continue;
                }
                Err(error) => return Err(error.into()),
            }
        }
        Err(Error::Credentials("retry attempts exhausted"))
    }
}

fn endpoint(resource: &str, id: Option<&str>) -> Result<String> {
    if !matches!(
        resource,
        "genericClass"
            | "genericObject"
            | "loyaltyClass"
            | "loyaltyObject"
            | "offerClass"
            | "offerObject"
            | "eventTicketClass"
            | "eventTicketObject"
            | "flightClass"
            | "flightObject"
    ) {
        return Err(Error::InvalidPass("unknown Google resource".into()));
    }
    let mut url = reqwest::Url::parse("https://wallet.invalid/")
        .map_err(|_| Error::InvalidPass("resource URL".into()))?;
    url.path_segments_mut()
        .map_err(|_| Error::InvalidPass("resource URL".into()))?
        .pop_if_empty()
        .push(resource);
    if let Some(id) = id {
        url.path_segments_mut()
            .map_err(|_| Error::InvalidPass("object ID".into()))?
            .push(id);
    }
    Ok(url.path().to_string())
}

async fn parse(response: Response, endpoint: &str) -> Result<Value> {
    let status = response.status();
    let bytes = response.bytes().await?;
    if !status.is_success() {
        return Err(Error::Request {
            endpoint: endpoint.into(),
            status: status.as_u16(),
            body: String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
    if bytes.is_empty() {
        return Ok(json!({}));
    }
    Ok(serde_json::from_slice(&bytes)?)
}

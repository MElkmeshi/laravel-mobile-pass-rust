//! Environment-backed package settings.

use laravel::config::Section;

/// Wallet credentials, endpoints, and update settings.
///
/// Debug output intentionally excludes every setting, including credentials.
#[derive(Clone, Section)]
pub struct Config {
    /// Register the bundled PassKit and Google callback routes.
    #[env("MOBILE_PASS_ROUTES", default = true)]
    pub routes: bool,
    /// URL prefix before `/passkit/v1`.
    #[env("MOBILE_PASS_ROUTE_PREFIX", default = "")]
    pub route_prefix: String,
    /// Apple organization display name.
    #[env("MOBILE_PASS_APPLE_ORGANIZATION_NAME", default = "")]
    pub apple_organization_name: String,
    /// Apple pass type identifier.
    #[env("MOBILE_PASS_APPLE_TYPE_IDENTIFIER", default = "")]
    pub apple_type_identifier: String,
    /// Apple developer team identifier.
    #[env("MOBILE_PASS_APPLE_TEAM_IDENTIFIER", default = "")]
    pub apple_team_identifier: String,
    /// Base64 encoded PKCS12 certificate, mutually exclusive with the path.
    #[env("MOBILE_PASS_APPLE_CERTIFICATE", default = "")]
    pub apple_certificate: String,
    /// PKCS12 certificate path.
    #[env("MOBILE_PASS_APPLE_CERTIFICATE_PATH", default = "")]
    pub apple_certificate_path: String,
    /// PKCS12 certificate password.
    #[env("MOBILE_PASS_APPLE_CERTIFICATE_PASSWORD", default = "")]
    pub apple_certificate_password: String,
    /// Apple WWDR intermediate certificate PEM path for pass signing.
    #[env("MOBILE_PASS_APPLE_WWDR_PATH", default = "")]
    pub apple_wwdr_path: String,
    /// Secret embedded in passes when per-pass tokens are disabled.
    #[env("MOBILE_PASS_APPLE_WEBSERVICE_SECRET", default = "")]
    pub apple_webservice_secret: String,
    /// HTTPS origin with any application prefix, used in generated passes.
    #[env("MOBILE_PASS_APPLE_WEBSERVICE_HOST", default = "")]
    pub apple_webservice_host: String,
    /// Application URL used when no explicit web service host is configured.
    #[env("APP_URL", default = "http://localhost")]
    pub app_url: String,
    /// Derive authentication tokens per serial using the shared secret and app key.
    #[env("MOBILE_PASS_APPLE_PER_PASS_TOKENS", default = false)]
    pub apple_per_pass_tokens: bool,
    /// Accept the shared secret only for records that still carry it.
    #[env("MOBILE_PASS_APPLE_WEBSERVICE_ACCEPT_SHARED_SECRET", default = true)]
    pub apple_accept_shared_secret: bool,
    /// Server-only key used when deriving per-pass tokens.
    #[env("APP_KEY", default = "")]
    pub app_key: String,
    /// APNs endpoint, overridable for local integration tests.
    #[env(
        "MOBILE_PASS_APPLE_PUSH_BASE_URL",
        default = "https://api.push.apple.com/3/device"
    )]
    pub apple_push_base_url: String,
    /// Google Wallet issuer identifier.
    #[env("MOBILE_PASS_GOOGLE_ISSUER_ID", default = "")]
    pub google_issuer_id: String,
    /// Service account JSON or base64 encoded JSON.
    #[env("MOBILE_PASS_GOOGLE_KEY", default = "")]
    pub google_key: String,
    /// Service account JSON path, mutually exclusive with inline JSON.
    #[env("MOBILE_PASS_GOOGLE_KEY_PATH", default = "")]
    pub google_key_path: String,
    /// Allowed origins in Google save links, separated by commas.
    #[env("MOBILE_PASS_GOOGLE_ORIGINS", separator = ",")]
    pub google_origins: Vec<String>,
    /// Google Wallet REST endpoint.
    #[env(
        "MOBILE_PASS_GOOGLE_API_BASE_URL",
        default = "https://walletobjects.googleapis.com/walletobjects/v1"
    )]
    pub google_api_base_url: String,
    /// Queue connection for updates. Empty means synchronous.
    #[env("MOBILE_PASS_QUEUE_CONNECTION", default = "")]
    pub queue_connection: String,
    /// Queue name used for update jobs.
    #[env("MOBILE_PASS_QUEUE_NAME", default = "default")]
    pub queue_name: String,
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config").finish_non_exhaustive()
    }
}

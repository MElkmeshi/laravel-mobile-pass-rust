use std::{
    collections::BTreeMap,
    fmt,
    io::{Cursor, Read, Write},
    path::Path,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use openssl::{
    hash::MessageDigest,
    pkcs7::{Pkcs7, Pkcs7Flags},
    pkcs12::Pkcs12,
    pkey::{PKey, Private},
    sign::Signer,
    stack::Stack,
    x509::{X509, store::X509StoreRef},
};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::*;

/// PKCS#12 signing material and its certificate chain. Debug never exposes the private key.
pub struct SigningIdentity {
    certificate: X509,
    private_key: PKey<Private>,
    chain: Stack<X509>,
}
impl fmt::Debug for SigningIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningIdentity")
            .field("chain_length", &self.chain.len())
            .finish_non_exhaustive()
    }
}
impl SigningIdentity {
    /// Reads DER PKCS#12 bytes and its embedded chain using the supplied password.
    pub fn from_pkcs12(der: &[u8], password: &str) -> Result<Self> {
        let parsed = Pkcs12::from_der(der)?.parse2(password)?;
        let certificate = parsed
            .cert
            .ok_or_else(|| Error::InvalidCertificate("PKCS#12 contains no certificate".into()))?;
        let private_key = parsed
            .pkey
            .ok_or_else(|| Error::InvalidCertificate("PKCS#12 contains no private key".into()))?;
        if !certificate.public_key()?.public_eq(&private_key) {
            return Err(Error::InvalidCertificate(
                "certificate and private key do not match".into(),
            ));
        }
        Ok(Self {
            certificate,
            private_key,
            chain: match parsed.ca {
                Some(chain) => chain,
                None => Stack::new()?,
            },
        })
    }
    /// Reads a PKCS#12 file without copying it to a temporary path.
    pub fn from_file(path: impl AsRef<Path>, password: &str) -> Result<Self> {
        Self::from_pkcs12(&std::fs::read(path)?, password)
    }
    /// Reads a base64-encoded PKCS#12 configuration value.
    pub fn from_base64(encoded: &str, password: &str) -> Result<Self> {
        let der = STANDARD
            .decode(encoded)
            .map_err(|e| Error::InvalidCertificate(e.to_string()))?;
        Self::from_pkcs12(&der, password)
    }
    /// Appends PEM certificates, typically the Apple WWDR intermediate certificate.
    pub fn with_chain_pem(mut self, pem: &[u8]) -> Result<Self> {
        for certificate in X509::stack_from_pem(pem)? {
            self.chain.push(certificate)?;
        }
        Ok(self)
    }
    /// Returns the leaf certificate without exposing the private key.
    pub fn certificate(&self) -> &openssl::x509::X509Ref {
        &self.certificate
    }
    /// Signs arbitrary binary data with detached PKCS#7 and returns DER bytes.
    ///
    /// This is also the Apple personalization-token signature format. Token bytes are
    /// signed verbatim, without newline or character-set normalization.
    pub fn sign(&self, bytes: &[u8]) -> Result<Vec<u8>> {
        Ok(Pkcs7::sign(
            &self.certificate,
            &self.private_key,
            &self.chain,
            bytes,
            Pkcs7Flags::BINARY | Pkcs7Flags::DETACHED,
        )?
        .to_der()?)
    }
}

/// Derives the PHP package's per-pass HMAC-SHA256 token using the literal configured app key.
/// Base64-prefixed Laravel app keys are intentionally not decoded.
pub fn authentication_token(
    serial: &str,
    web_service_secret: &str,
    app_key: &str,
) -> Result<String> {
    if app_key.is_empty() {
        return Err(Error::InvalidPass(
            "per-pass tokens require an app key".into(),
        ));
    }
    let key = PKey::hmac(format!("{web_service_secret}{app_key}").as_bytes())?;
    let mut signer = Signer::new(MessageDigest::sha256(), &key)?;
    signer.update(serial.as_bytes())?;
    Ok(hex(&signer.sign_to_vec()?))
}

/// Resolves image references while leaving remote fetching policy with the application.
pub trait ImageResolver {
    /// Returns the raw image bytes for a local path or a remote URL.
    fn resolve(&self, path: &str, remote: bool) -> Result<Vec<u8>>;
}
impl<F> ImageResolver for F
where
    F: Fn(&str, bool) -> Result<Vec<u8>>,
{
    fn resolve(&self, path: &str, remote: bool) -> Result<Vec<u8>> {
        self(path, remote)
    }
}
/// Filesystem-only image loader. Remote references fail instead of triggering implicit requests.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalImageResolver;
impl ImageResolver for LocalImageResolver {
    fn resolve(&self, path: &str, remote: bool) -> Result<Vec<u8>> {
        if remote {
            return Err(Error::RemoteImage(path.into()));
        }
        Ok(std::fs::read(path)?)
    }
}

impl ApplePassBuilder {
    /// Generates an archive using local images and a supplied signing identity.
    pub fn generate(&self, identity: &SigningIdentity) -> Result<Vec<u8>> {
        self.generate_with(identity, &LocalImageResolver)
    }
    /// Generates a signed archive with application-controlled image resolution.
    pub fn generate_with(
        &self,
        identity: &SigningIdentity,
        resolver: &impl ImageResolver,
    ) -> Result<Vec<u8>> {
        let files = self.archive_files(resolver)?;
        let manifest: BTreeMap<_, _> = files
            .iter()
            .map(|(name, bytes)| (name.clone(), sha1(bytes)))
            .collect();
        let manifest = serde_json::to_vec(&manifest)?;
        let signature = identity.sign(&manifest)?;
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, bytes) in files
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_slice()))
            .chain([
                ("manifest.json", manifest.as_slice()),
                ("signature", signature.as_slice()),
            ])
        {
            zip.start_file(
                name,
                SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            )?;
            zip.write_all(bytes)?;
        }
        Ok(zip.finish()?.into_inner())
    }
    /// Assembles unsigned pass assets. No manifest or signature is included.
    pub fn archive_files(
        &self,
        resolver: &impl ImageResolver,
    ) -> Result<BTreeMap<String, Vec<u8>>> {
        let mut files = BTreeMap::new();
        files.insert("pass.json".into(), serde_json::to_vec(&self.data()?)?);
        for (name, image) in &self.images {
            if self.personalized && name == "personalizationLogo" {
                continue;
            }
            add_image(&mut files, "", name, image, resolver)?;
        }
        for (language, locale) in &self.locales {
            safe_component(language)?;
            let prefix = format!("{language}.lproj/");
            if !locale.strings.is_empty() {
                let strings = locale
                    .strings
                    .iter()
                    .map(|(key, value)| {
                        format!(
                            "\"{}\" = \"{}\";\n",
                            escape_strings(key),
                            escape_strings(value)
                        )
                    })
                    .collect::<String>();
                files.insert(format!("{prefix}pass.strings"), strings.into_bytes());
            }
            for (name, image) in &locale.images {
                add_image(&mut files, &prefix, name, image, resolver)?;
            }
        }
        if !self.personalized
            && let Some(personalization) = &self.personalization
        {
            files.insert(
                "personalization.json".into(),
                serde_json::to_vec(personalization)?,
            );
        }
        if !files.contains_key("icon.png") {
            return Err(Error::InvalidAsset(
                "icon.png is required to generate a pass".into(),
            ));
        }
        Ok(files)
    }
}

fn add_image(
    files: &mut BTreeMap<String, Vec<u8>>,
    prefix: &str,
    name: &str,
    image: &Image,
    resolver: &impl ImageResolver,
) -> Result<()> {
    safe_component(name)?;
    for (path, scale) in image.paths().into_iter().zip(["", "@2x", "@3x"]) {
        if let Some(path) = path.filter(|p| !p.is_empty()) {
            files.insert(
                format!("{prefix}{name}{scale}.png"),
                resolver.resolve(path, image.is_remote)?,
            );
        }
    }
    Ok(())
}
fn safe_component(value: &str) -> Result<()> {
    if value.is_empty()
        || !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(Error::InvalidAsset(value.into()));
    }
    Ok(())
}
fn escape_strings(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}
fn sha1(bytes: &[u8]) -> String {
    hex(&Sha1::digest(bytes))
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Limits applied before decompressing untrusted archives.
#[derive(Clone, Copy, Debug)]
pub struct ArchiveLimits {
    /// Maximum number of ZIP entries.
    pub max_entries: usize,
    /// Maximum total uncompressed bytes.
    pub max_uncompressed_bytes: u64,
}
impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_entries: 1024,
            max_uncompressed_bytes: 64 * 1024 * 1024,
        }
    }
}

/// In-memory PKPass reader. Parsing does not imply signature trust.
///
/// Call `verify` with an explicit trust store before trusting an untrusted pass.
#[derive(Clone, Debug)]
pub struct PkPassReader {
    files: BTreeMap<String, Vec<u8>>,
    order: Vec<String>,
    pass: Value,
    manifest: Value,
}
impl PkPassReader {
    /// Opens a pass file with default limits.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_bytes(&std::fs::read(path)?)
    }
    /// Opens an in-memory archive with default limits, without verifying trust.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        Self::with_limits(bytes, ArchiveLimits::default())
    }
    /// Opens an in-memory archive with explicit decompression limits.
    pub fn with_limits(bytes: &[u8], limits: ArchiveLimits) -> Result<Self> {
        let mut zip = ZipArchive::new(Cursor::new(bytes))?;
        if zip.len() > limits.max_entries {
            return Err(Error::InvalidArchive("too many files".into()));
        }
        let mut files = BTreeMap::new();
        let mut order = Vec::new();
        let mut total = 0_u64;
        for index in 0..zip.len() {
            let mut file = zip.by_index(index)?;
            let name = file.name()?.into_owned();
            let path = if file.is_dir() {
                name.trim_end_matches('/')
            } else {
                &name
            };
            if file.enclosed_name().is_none()
                || name.contains('\\')
                || path
                    .split('/')
                    .any(|part| part == ".." || part == "." || part.is_empty())
            {
                return Err(Error::InvalidArchive(format!("unsafe archive path {name}")));
            }
            if files.contains_key(&name) {
                return Err(Error::InvalidArchive(format!("duplicate file {name}")));
            }
            let remaining = limits.max_uncompressed_bytes.saturating_sub(total);
            if file.size() > remaining {
                return Err(Error::InvalidArchive(
                    "uncompressed size limit exceeded".into(),
                ));
            }
            let mut data = Vec::new();
            (&mut file)
                .take(remaining.saturating_add(1))
                .read_to_end(&mut data)?;
            total = total
                .checked_add(data.len() as u64)
                .ok_or_else(|| Error::InvalidArchive("archive size overflow".into()))?;
            if total > limits.max_uncompressed_bytes {
                return Err(Error::InvalidArchive(
                    "uncompressed size limit exceeded".into(),
                ));
            }
            order.push(name.clone());
            files.insert(name, data);
        }
        let parse = |name: &str| -> Result<Value> {
            let data = files
                .get(name)
                .ok_or_else(|| Error::InvalidArchive(format!("missing {name}")))?;
            let value: Value = serde_json::from_slice(data)?;
            if !value.is_object() {
                return Err(Error::InvalidArchive(format!(
                    "{name} must contain an object"
                )));
            }
            Ok(value)
        };
        let pass = parse("pass.json")?;
        let manifest = parse("manifest.json")?;
        Ok(Self {
            files,
            order,
            pass,
            manifest,
        })
    }
    /// Returns names in archive order, as in the PHP reader.
    pub fn containing_files(&self) -> &[String] {
        &self.order
    }
    /// Checks whether an entry is present.
    pub fn contains_file(&self, name: &str) -> bool {
        self.files.contains_key(name)
    }
    /// Returns raw entry bytes, or None if absent.
    pub fn file_content(&self, name: &str) -> Option<&[u8]> {
        self.files.get(name).map(Vec::as_slice)
    }
    /// Returns all pass properties.
    pub fn pass_properties(&self) -> &Value {
        &self.pass
    }
    /// Reads exact keys or dot-separated paths, including numeric array indices.
    pub fn pass_property(&self, key: &str) -> Option<&Value> {
        property(&self.pass, key)
    }
    /// Returns the manifest.
    pub fn manifest_properties(&self) -> &Value {
        &self.manifest
    }
    /// Reads a manifest entry, preferring exact dotted filenames over path lookup.
    pub fn manifest_property(&self, key: &str) -> Option<&Value> {
        property(&self.manifest, key)
    }
    /// Returns the same files/manifest/pass envelope as PHP's reader.
    pub fn to_content(&self) -> Value {
        json!({"files": self.order, "manifest": self.manifest, "pass": self.pass})
    }
    /// Hydrates a builder from pass content. Image references and localization require stored state.
    pub fn builder(&self) -> Result<ApplePassBuilder> {
        ApplePassBuilder::from_content(self.pass.clone())
    }
    /// Verifies that the manifest covers every asset and all SHA-1 hashes match.
    /// This does not authenticate who created the manifest.
    pub fn verify_integrity(&self) -> Result<()> {
        let manifest = self
            .manifest
            .as_object()
            .ok_or_else(|| Error::InvalidArchive("manifest must be an object".into()))?;
        for name in self.files.keys().filter(|name| {
            name.as_str() != "manifest.json" && name.as_str() != "signature" && !name.ends_with('/')
        }) {
            if !manifest.contains_key(name) {
                return Err(Error::InvalidArchive(format!("unsigned file {name}")));
            }
        }
        for (name, digest) in manifest {
            if name == "manifest.json" || name == "signature" {
                return Err(Error::InvalidArchive(format!(
                    "manifest must not include {name}"
                )));
            }
            let data = self
                .file_content(name)
                .ok_or_else(|| Error::InvalidArchive(format!("missing manifest asset {name}")))?;
            if digest.as_str() != Some(sha1(data).as_str()) {
                return Err(Error::InvalidArchive(format!("hash mismatch for {name}")));
            }
        }
        Ok(())
    }
    /// Verifies the detached signature against an explicit certificate trust store.
    pub fn verify_signature(&self, trust: &X509StoreRef) -> Result<()> {
        let signature = self
            .file_content("signature")
            .ok_or_else(|| Error::InvalidArchive("missing signature".into()))?;
        let manifest = self
            .file_content("manifest.json")
            .ok_or_else(|| Error::InvalidArchive("missing manifest.json".into()))?;
        let signature = Pkcs7::from_der(signature)?;
        let certificates = Stack::new()?;
        signature.verify(
            &certificates,
            trust,
            Some(manifest),
            None,
            Pkcs7Flags::BINARY,
        )?;
        Ok(())
    }
    /// Verifies asset integrity and signer trust. No system trust roots are implicitly added.
    pub fn verify(&self, trust: &X509StoreRef) -> Result<()> {
        self.verify_integrity()?;
        self.verify_signature(trust)
    }
}
fn property<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    if let Some(direct) = value.get(key) {
        return Some(direct);
    }
    let mut current = value;
    for segment in key.split('.') {
        current = if let Some(array) = current.as_array() {
            array.get(segment.parse::<usize>().ok()?)?
        } else {
            current.get(segment)?
        };
    }
    Some(current)
}

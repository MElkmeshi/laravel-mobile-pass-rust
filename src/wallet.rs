//! Persist, issue, download, and update passes from a Laravel application.

use crate::{
    Config, MobilePass, NewPass, PassStore, Platform, apple::*, events::PassPersonalized, google::*,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::http::{Download, Response};
use laravel::prelude::*;
use openssl::pkcs12::Pkcs12;
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

/// Load the configured Apple signing certificate and optional WWDR chain.
pub fn signing_identity(config: &Config) -> laravel::Result<SigningIdentity> {
    let bytes = certificate_bytes(config)?;
    let mut identity = SigningIdentity::from_pkcs12(&bytes, &config.apple_certificate_password)?;
    if !config.apple_wwdr_path.is_empty() {
        identity = identity.with_chain_pem(&std::fs::read(&config.apple_wwdr_path)?)?;
    }
    Ok(identity)
}

fn certificate_bytes(config: &Config) -> laravel::Result<Vec<u8>> {
    if config.apple_certificate.is_empty() == config.apple_certificate_path.is_empty() {
        return Err(crate::apple::Error::InvalidCertificate(
            "configure exactly one of certificate and certificate_path".into(),
        )
        .into());
    }
    if !config.apple_certificate.is_empty() {
        return Ok(STANDARD.decode(&config.apple_certificate)?);
    }
    Ok(std::fs::read(&config.apple_certificate_path)?)
}

/// Load a Google signer from the application's final configuration.
pub fn google_signer(config: &Config) -> laravel::Result<GoogleJwtSigner> {
    if !config.google_key.is_empty() && !config.google_key_path.is_empty() {
        return Err(crate::google::Error::Credentials(
            "configure exactly one service account key source",
        )
        .into());
    }
    let credentials = GoogleCredentials::load(
        &config.google_issuer_id,
        (!config.google_key.is_empty()).then_some(config.google_key.as_str()),
        (!config.google_key_path.is_empty()).then(|| Path::new(&config.google_key_path)),
    )?;
    Ok(GoogleJwtSigner::new(credentials).with_origins(config.google_origins.clone()))
}

/// Apply application metadata and update authentication to a new Apple builder.
pub fn configure_apple(
    mut builder: ApplePassBuilder,
    config: &Config,
) -> laravel::Result<ApplePassBuilder> {
    for (name, value) in [
        ("organizationName", &config.apple_organization_name),
        ("passTypeIdentifier", &config.apple_type_identifier),
        ("teamIdentifier", &config.apple_team_identifier),
    ] {
        if builder
            .properties()
            .get(name)
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
            && !value.is_empty()
        {
            builder = builder.property(name, value.as_str());
        }
    }
    let serial = builder
        .properties()
        .get("serialNumber")
        .and_then(Value::as_str)
        .or_abort(422)?
        .to_owned();
    let host = if config.apple_webservice_host.is_empty() {
        &config.app_url
    } else {
        &config.apple_webservice_host
    };
    laravel::abort_if(
        !config.apple_webservice_host.is_empty() && !host.starts_with("https://"),
        422,
    )?;
    if !config.apple_webservice_secret.is_empty() && host.starts_with("https://") {
        let token = if config.apple_per_pass_tokens {
            authentication_token(&serial, &config.apple_webservice_secret, &config.app_key)?
        } else {
            config.apple_webservice_secret.clone()
        };
        builder = builder.web_service(
            &format!(
                "{}{}",
                host.trim_end_matches('/'),
                config.route_prefix.trim_end_matches('/')
            ),
            &token,
        )?;
    }
    Ok(builder)
}

/// Persist a configured Apple pass and its enrollment requirements.
pub async fn save_apple(builder: ApplePassBuilder) -> laravel::Result<MobilePass> {
    let store = laravel::resolve::<dyn PassStore>().await?;
    let config = laravel::config();
    let builder = configure_apple(builder, config.section::<Config>())?;
    let state = builder.state()?;
    let pass = store
        .create(NewPass {
            pass_serial: state.content["serialNumber"].as_str().or_abort(422)?.into(),
            pass_type: builder.pass_type().as_str().into(),
            platform: Platform::Apple,
            builder_name: builder.name().into(),
            content: state.content,
            images: serde_json::to_value(state.images)?,
            locales: Some(serde_json::to_value(state.locales)?),
            download_name: state.download_name,
            model_id: None,
            model_type: None,
        })
        .await?;
    if let Some(personalization) = state.personalization {
        store
            .save_personalization(
                pass.id,
                &personalization.description,
                serde_json::to_value(personalization.required_personalization_fields)?,
                personalization.terms_and_conditions,
            )
            .await?;
    }
    Ok(pass)
}

/// Create or update a Google object before persisting its PHP-compatible content.
pub async fn save_google(builder: &GooglePassBuilder) -> laravel::Result<MobilePass> {
    let content = laravel::resolve::<dyn crate::WalletActions>()
        .await?
        .create_google_object(builder)
        .await?;
    let kind = PassKind::from_class_resource(&content.google_class_type)?;
    let builder_name = match kind {
        PassKind::Generic => "generic",
        PassKind::Loyalty => "loyalty",
        PassKind::Offer => "offer",
        PassKind::EventTicket => "event_ticket",
        PassKind::Boarding => "boarding",
    };
    laravel::resolve::<dyn PassStore>()
        .await?
        .create(NewPass {
            pass_serial: content.google_object_id.clone(),
            pass_type: kind.pass_type().into(),
            platform: Platform::Google,
            builder_name: builder_name.into(),
            content: serde_json::to_value(content)?,
            images: json!([]),
            locales: None,
            download_name: None,
            model_id: None,
            model_type: None,
        })
        .await
}

impl MobilePass {
    /// Restore an Apple builder, including images, locales, and enrollment state.
    pub async fn builder(&self) -> laravel::Result<ApplePassBuilder> {
        laravel::abort_unless(self.is_apple(), 422)?;
        let store = laravel::resolve::<dyn PassStore>().await?;
        let record = store.personalization(self.id).await?;
        let personalized = record
            .as_ref()
            .is_some_and(|record| record.personalized_at.is_some());
        let personalization = record
            .map(|record| -> laravel::Result<Personalization> {
                Ok(Personalization {
                    description: record.description,
                    required_personalization_fields: serde_json::from_value(
                        record.required_fields,
                    )?,
                    terms_and_conditions: record.terms_and_conditions,
                })
            })
            .transpose()?;
        let images = if self.images.is_array() && self.images.as_array().is_some_and(Vec::is_empty)
        {
            BTreeMap::new()
        } else {
            serde_json::from_value(self.images.clone())?
        };
        Ok(ApplePassBuilder::hydrate(ApplePassState {
            content: self.content.clone(),
            images,
            locales: self
                .locales
                .clone()
                .map(serde_json::from_value)
                .transpose()?
                .unwrap_or_default(),
            download_name: self.download_name.clone(),
            personalization,
            personalized,
        })?)
    }

    /// Update a named Apple field and notify registered devices.
    pub async fn update_field(
        &mut self,
        key: &str,
        value: impl Into<Value>,
        change_message: Option<&str>,
        label: Option<&str>,
    ) -> laravel::Result<()> {
        let builder = self
            .builder()
            .await?
            .update_field(key, value, change_message, label);
        let state = builder.state()?;
        laravel::resolve::<dyn PassStore>()
            .await?
            .update(
                self,
                state.content,
                serde_json::to_value(state.images)?,
                Some(serde_json::to_value(state.locales)?),
            )
            .await
    }

    /// Whether the latest wallet state says the pass remains installed.
    pub async fn is_currently_in_wallet(&self) -> laravel::Result<bool> {
        laravel::resolve::<dyn PassStore>()
            .await?
            .is_in_wallet(self)
            .await
    }

    /// A signed Apple download URL or a signed Google save URL.
    pub async fn add_to_wallet_url(&self) -> laravel::Result<String> {
        if self.is_apple() {
            return laravel::url::signed_route(crate::http::download, self.id);
        }
        let signer = laravel::resolve::<GoogleJwtSigner>().await?;
        Ok(signer.save_url(&serde_json::from_value(self.content.clone())?)?)
    }

    /// Generate a signed Apple archive using the application's credentials.
    pub async fn generate(&self) -> laravel::Result<Vec<u8>> {
        generate(self).await
    }

    /// Download an Apple pass, with a safe attachment filename.
    pub async fn download(&self) -> laravel::Result<Download> {
        Ok(Download::new(
            format!(
                "{}.pkpass",
                self.download_name
                    .as_deref()
                    .unwrap_or("pass")
                    .trim_end_matches(".pkpass")
            ),
            generate(self).await?,
        )
        .content_type("application/vnd.apple.pkpass"))
    }

    /// Attach a generated Apple pass to a Laravel mailable.
    pub async fn to_mail_attachment(&self) -> laravel::Result<laravel::mail::Attachment> {
        Ok(laravel::mail::Attachment::from_bytes(
            generate(self).await?,
            format!(
                "{}.pkpass",
                self.download_name
                    .as_deref()
                    .unwrap_or("pass")
                    .trim_end_matches(".pkpass")
            ),
        )
        .content_type("application/vnd.apple.pkpass"))
    }

    /// Serve an Apple download or redirect to the Google save link.
    pub async fn to_response(&self) -> laravel::Result<Response> {
        response(self).await
    }
}

/// Generate an Apple archive, resolving remote artwork before signing.
pub async fn generate(pass: &MobilePass) -> laravel::Result<Vec<u8>> {
    let builder = pass.builder().await?;
    let config = laravel::config();
    let identity = signing_identity(config.section::<Config>())?;
    let mut remote = BTreeMap::new();
    let client = reqwest::Client::new();
    for image in builder.images.values().chain(
        builder
            .locales
            .values()
            .flat_map(|locale| locale.images.values()),
    ) {
        if !image.is_remote {
            continue;
        }
        for url in [
            Some(image.x1_path.as_str()),
            image.x2_path.as_deref(),
            image.x3_path.as_deref(),
        ]
        .into_iter()
        .flatten()
        {
            if remote.contains_key(url) {
                continue;
            }
            let bytes = client
                .get(url)
                .timeout(std::time::Duration::from_secs(30))
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?;
            remote.insert(url.to_owned(), bytes.to_vec());
        }
    }
    Ok(
        builder.generate_with(&identity, &|path: &str, is_remote: bool| {
            if is_remote {
                return remote
                    .get(path)
                    .cloned()
                    .ok_or_else(|| crate::apple::Error::RemoteImage(path.into()));
            }
            Ok(std::fs::read(path)?)
        })?,
    )
}

/// Serve a pass in the format its wallet expects.
pub async fn response(pass: &MobilePass) -> laravel::Result<Response> {
    if pass.is_apple() {
        return Ok(pass.download().await?.into_response());
    }
    Ok(Redirect::to(pass.add_to_wallet_url().await?).into_response())
}

pub(crate) async fn notify_google(pass: &MobilePass) -> laravel::Result<()> {
    laravel::resolve::<GoogleWalletClient>()
        .await?
        .update_content(&serde_json::from_value(pass.content.clone())?)
        .await?;
    Ok(())
}

pub(crate) async fn notify_apple(pass: &MobilePass) -> laravel::Result<()> {
    let store = laravel::resolve::<dyn PassStore>().await?;
    let registrations = store.registrations(pass.id).await?;
    if registrations.is_empty() {
        return Ok(());
    }
    let app_config = laravel::config();
    let config = app_config.section::<Config>();
    let parsed = Pkcs12::from_der(&certificate_bytes(config)?)?
        .parse2(&config.apple_certificate_password)?;
    let mut pem = parsed.cert.or_abort(500)?.to_pem()?;
    pem.extend(parsed.pkey.or_abort(500)?.private_key_to_pem_pkcs8()?);
    if let Some(chain) = parsed.ca {
        for cert in chain {
            pem.extend(cert.to_pem()?);
        }
    }
    let client = reqwest::Client::builder()
        .identity(reqwest::Identity::from_pem(&pem)?)
        .build()?;
    for registration in registrations {
        let Some(device) = store.device(&registration.device_id).await? else {
            continue;
        };
        let mut url =
            reqwest::Url::parse(&config.apple_push_base_url).map_err(|_| laravel::abort(500))?;
        url.path_segments_mut()
            .map_err(|_| laravel::abort(500))?
            .pop_if_empty()
            .push(&device.push_token);
        let response = client
            .post(url)
            .header("apns-topic", &registration.pass_type_id)
            .timeout(std::time::Duration::from_secs(30))
            .json(&json!({}))
            .send()
            .await?;
        if response.status() == reqwest::StatusCode::GONE {
            store.remove_registration(registration).await?;
            continue;
        }
        response.error_for_status()?;
    }
    Ok(())
}

pub(crate) async fn personalize(
    pass: &MobilePass,
    token: &str,
    info: Value,
) -> laravel::Result<Vec<u8>> {
    let store = laravel::resolve::<dyn PassStore>().await?;
    let mut record = store.personalization(pass.id).await?.or_abort(404)?;
    let config = laravel::config();
    let signature = signing_identity(config.section::<Config>())?.sign(token.as_bytes())?;
    store.personalized(&mut record, token, info.clone()).await?;
    let mut pass = pass.clone();
    if let Err(error) = store.touch(&mut pass).await {
        laravel::report(error);
    }
    PassPersonalized {
        pass,
        submitted_info: info,
    }
    .dispatch()
    .await?;
    Ok(signature)
}

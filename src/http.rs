//! PassKit web service and authenticated Google Wallet callbacks.

use crate::{Config, MobilePass, PassStore, WalletActions, events::AppleMobilePassLogsReceived};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Deserialize;
use serde_json::{Value, json};
use subtle::ConstantTimeEq;

/// Register routes beneath a prefix, for example `/wallet`.
pub fn routes(router: &mut laravel::routing::Router, prefix: &str) {
    router
        .prefix(&format!("{}/passkit/v1", prefix.trim_end_matches('/')))
        .group(|router| {
            router.post(
                "/devices/{deviceId}/registrations/{passTypeId}/{passSerial}",
                register_device,
            );
            router.delete(
                "/devices/{deviceId}/registrations/{passTypeId}/{passSerial}",
                unregister_device,
            );
            router.get(
                "/devices/{deviceId}/registrations/{passTypeId}",
                associated_serials,
            );
            router.get("/passes/{passTypeId}/{passSerial}", updated_pass);
            router.post("/passes/{passTypeId}/{passSerial}/personalize", personalize);
            router.post("/log", logs);
            router.get("/apple/{mobilePass}/download", download);
            router.post("/google/callbacks", google_callback);
        });
}

async fn authenticated_pass(request: &Request) -> laravel::Result<MobilePass> {
    let store = laravel::resolve::<dyn PassStore>().await?;
    let pass = store
        .find_serial(request.route("passSerial").or_abort(404)?)
        .await?
        .or_abort(404)?;
    laravel::abort_unless(pass.is_apple(), 404)?;
    laravel::abort_unless(
        pass.content
            .get("passTypeIdentifier")
            .and_then(Value::as_str)
            == request.route("passTypeId"),
        404,
    )?;
    let app_config = laravel::config();
    let config = app_config.section::<Config>();
    laravel::abort_if(config.apple_webservice_secret.is_empty(), 401)?;
    let provided = request.header("authorization").unwrap_or("");
    let expected = if config.apple_per_pass_tokens {
        crate::apple::authentication_token(
            &pass.pass_serial,
            &config.apple_webservice_secret,
            &config.app_key,
        )?
    } else {
        config.apple_webservice_secret.clone()
    };
    if bool::from(
        format!("ApplePass {expected}")
            .as_bytes()
            .ct_eq(provided.as_bytes()),
    ) {
        return Ok(pass);
    }
    if config.apple_per_pass_tokens
        && config.apple_accept_shared_secret
        && pass
            .content
            .get("authenticationToken")
            .and_then(Value::as_str)
            == Some(config.apple_webservice_secret.as_str())
        && bool::from(
            format!("ApplePass {}", config.apple_webservice_secret)
                .as_bytes()
                .ct_eq(provided.as_bytes()),
        )
    {
        return Ok(pass);
    }
    Err(laravel::abort(401))
}

#[derive(Deserialize, laravel::validation::Validate)]
struct RegistrationInput {
    #[serde(rename = "pushToken")]
    push_token: String,
}

/// Register a device once, while updating its current push token on every request.
pub async fn register_device(request: Request) -> laravel::Result<StatusCode> {
    let pass = authenticated_pass(&request).await?;
    let input: RegistrationInput = request.json()?;
    laravel::abort_if(input.push_token.is_empty(), 422)?;
    let actions = laravel::resolve::<dyn WalletActions>().await?;
    let created = actions
        .register_device(
            &pass,
            request.route("deviceId").or_abort(404)?,
            &input.push_token,
            request.route("passTypeId").or_abort(404)?,
        )
        .await?;
    Ok(if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    })
}

/// Remove a device's installation. Repeating this request succeeds.
pub async fn unregister_device(request: Request) -> laravel::Result<StatusCode> {
    let pass = authenticated_pass(&request).await?;
    laravel::resolve::<dyn WalletActions>()
        .await?
        .unregister_device(&pass, request.route("deviceId").or_abort(404)?)
        .await?;
    Ok(StatusCode::OK)
}

#[laravel::query]
struct UpdateQuery {
    #[serde(rename = "passesUpdatedSince")]
    passes_updated_since: Option<String>,
}

/// Return the latest registered serial numbers and a polling cursor.
pub async fn associated_serials(request: Request) -> laravel::Result<Response> {
    let query: UpdateQuery = request.query().await?;
    let since = query
        .passes_updated_since
        .map(|date| date.parse::<Timestamp>())
        .transpose()
        .map_err(|_| laravel::abort(422))?;
    let store = laravel::resolve::<dyn PassStore>().await?;
    let passes = store
        .updated_passes(
            request.route("deviceId").or_abort(404)?,
            request.route("passTypeId").or_abort(404)?,
            since,
        )
        .await?;
    let Some(latest) = passes.iter().map(|pass| pass.updated_at).max() else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    Ok(Json(json!({"lastUpdated": latest.to_string(), "serialNumbers": passes.iter().map(|pass| &pass.pass_serial).collect::<Vec<_>>()})).into_response())
}

/// Download an updated signed pass, respecting the HTTP modification timestamp.
pub async fn updated_pass(request: Request) -> laravel::Result<Response> {
    let pass = authenticated_pass(&request).await?;
    let last_modified = chrono::DateTime::from_timestamp(pass.updated_at.as_second(), 0)
        .ok_or_else(|| laravel::abort(500))?;
    if let Some(since) = request
        .header("if-modified-since")
        .and_then(|value| chrono::DateTime::parse_from_rfc2822(value).ok())
        && since.timestamp() >= last_modified.timestamp()
    {
        return Ok(StatusCode::NOT_MODIFIED.into_response());
    }
    let bytes = crate::wallet::generate(&pass).await?;
    Ok(bytes
        .with_header("content-type", "application/vnd.apple.pkpass")
        .with_header(
            "last-modified",
            last_modified
                .format("%a, %d %b %Y %H:%M:%S GMT")
                .to_string(),
        ))
}

#[derive(Deserialize, laravel::validation::Validate)]
struct PersonalizationInput {
    #[serde(rename = "personalizationToken")]
    token: String,
    #[serde(rename = "requiredPersonalizationInfo")]
    info: Value,
}

/// Sign and persist Wallet's enrollment request.
pub async fn personalize(request: Request) -> laravel::Result<Response> {
    let pass = authenticated_pass(&request).await?;
    let input: PersonalizationInput = request.json()?;
    laravel::abort_if(input.token.is_empty() || !input.info.is_object(), 422)?;
    let bytes = laravel::resolve::<dyn WalletActions>()
        .await?
        .personalize(&pass, &input.token, input.info)
        .await?;
    Ok(bytes.with_header("content-type", "application/octet-stream"))
}

/// Emit the diagnostics Wallet supplies without trusting them as server logs.
pub async fn logs(request: Request) -> laravel::Result<StatusCode> {
    let body: Value = request.json()?;
    let logs = body
        .get("logs")
        .and_then(Value::as_array)
        .map(|logs| {
            logs.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    AppleMobilePassLogsReceived { logs }.dispatch().await?;
    Ok(StatusCode::OK)
}

/// Serve a pass only when its public download URL has a valid Laravel signature.
pub async fn download(request: Request) -> laravel::Result<Response> {
    laravel::abort_unless(request.has_valid_signature(), 403)?;
    let id = request.route_as("mobilePass")?;
    let pass = laravel::resolve::<dyn PassStore>()
        .await?
        .find(id)
        .await?
        .or_abort(404)?;
    crate::wallet::response(&pass).await
}

/// Authenticate the ECv2 signature chain before passing claims to the callback action.
pub async fn google_callback(request: Request) -> laravel::Result<StatusCode> {
    let verifier = laravel::resolve::<crate::google::GoogleCallbackVerifier>().await?;
    let verified = verifier
        .verify(request.content().or_abort(400)?)
        .await
        .map_err(|_| laravel::abort(401))?;
    laravel::resolve::<dyn WalletActions>()
        .await?
        .handle_google_callback(verified.into_claims())
        .await?;
    Ok(StatusCode::OK)
}

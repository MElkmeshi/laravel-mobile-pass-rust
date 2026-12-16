//! Package behavior through native Laravel requests, models, and jobs.

use async_trait::async_trait;
use base64::{Engine, engine::general_purpose::STANDARD};
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use serde_json::json;
use spatie_mobile_pass::apple::{
    ApplePassBuilder, FieldType, Image, ImageType, Personalization, PersonalizationField,
};
use spatie_mobile_pass::events::{AppleMobilePassLogsReceived, MobilePassAdded, MobilePassRemoved};
use spatie_mobile_pass::{
    Config, DatabaseStore, MobilePass, NewPass, PassStore, Platform, PushPassUpdateJob,
    WalletActions, service_provider,
};
use std::sync::{Arc, Mutex};

fn base_configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DATABASE_URL", "sqlite::memory:")
        .with_env("MOBILE_PASS_APPLE_WEBSERVICE_SECRET", "test-wallet-secret")
        .with_env("APP_KEY", "test-application-key")
        .with_providers(|providers| {
            providers.add(service_provider());
        })
}

fn configure() -> ApplicationBuilder {
    base_configure().refresh_database()
}

fn create() -> Application {
    configure().create()
}

fn per_pass_app() -> Application {
    configure()
        .with_env("MOBILE_PASS_APPLE_PER_PASS_TOKENS", "true")
        .create()
}

fn no_shared_app() -> Application {
    configure()
        .with_env("MOBILE_PASS_APPLE_PER_PASS_TOKENS", "true")
        .with_env("MOBILE_PASS_APPLE_WEBSERVICE_ACCEPT_SHARED_SECRET", "false")
        .create()
}

fn signed_configure() -> ApplicationBuilder {
    use openssl::{
        asn1::Asn1Time,
        hash::MessageDigest,
        pkcs12::Pkcs12,
        pkey::PKey,
        rsa::Rsa,
        x509::{X509, X509NameBuilder},
    };
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", "Synthetic Wallet integration test")
        .unwrap();
    let name = name.build();
    let mut certificate = X509::builder().unwrap();
    certificate.set_version(2).unwrap();
    certificate.set_subject_name(&name).unwrap();
    certificate.set_issuer_name(&name).unwrap();
    certificate.set_pubkey(&key).unwrap();
    certificate
        .set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    certificate
        .set_not_after(&Asn1Time::days_from_now(1).unwrap())
        .unwrap();
    certificate.sign(&key, MessageDigest::sha256()).unwrap();
    let certificate = certificate.build();
    let der = Pkcs12::builder()
        .name("test")
        .pkey(&key)
        .cert(&certificate)
        .build2("")
        .unwrap()
        .to_der()
        .unwrap();
    configure().with_config(move |config, _| {
        let config = config.section_mut::<Config>();
        config.apple_certificate = STANDARD.encode(&der);
        config.apple_certificate_path.clear();
        config.apple_certificate_password.clear();
        config.apple_type_identifier = "pass.test".into();
        config.apple_team_identifier = "TEAM".into();
        config.apple_organization_name = "Spatie".into();
        config.apple_webservice_host.clear();
        config.app_url = "https://example.test".into();
    })
}

fn signed_app() -> Application {
    signed_configure().create()
}

async fn pass(serial: &str, platform: Platform) -> laravel::Result<MobilePass> {
    DatabaseStore.create(NewPass {
        pass_serial: serial.into(), pass_type: "generic".into(), platform,
        builder_name: "generic".into(),
        content: match platform {
            Platform::Apple => json!({"formatVersion": 1, "serialNumber": serial,
                "passTypeIdentifier": "pass.test", "teamIdentifier": "TEAM", "organizationName": "Spatie",
                "description": "Test pass", "authenticationToken": "test-wallet-secret", "generic": {}}),
            Platform::Google => json!({"googleObjectId": format!("issuer.{serial}"),
                "googleClassType": "genericClass", "googleObjectPayload": {"state": "ACTIVE"}}),
        },
        images: json!({}), locales: None, download_name: None,
        model_id: Some(27), model_type: Some("customer".into()),
    }).await
}

fn registration(serial: &str) -> String {
    format!("/passkit/v1/devices/device-one/registrations/pass.test/{serial}")
}

#[laravel::test(app = create)]
async fn registration_is_idempotent_refreshes_push_token_and_emits_changes(
    app: Application,
) -> laravel::Result<()> {
    let pass = pass("membership", Platform::Apple).await?;
    let events = laravel::event::fake();
    for (token, status) in [("first-token", 201), ("replacement-token", 200)] {
        app.post(registration(&pass.pass_serial))
            .header("Authorization", "ApplePass test-wallet-secret")
            .json(json!({"pushToken": token}))
            .await
            .assert_status(status);
    }
    assert_eq!(DatabaseStore.registrations(pass.id).await?.len(), 1);
    assert_eq!(
        DatabaseStore
            .device("device-one")
            .await?
            .unwrap()
            .push_token,
        "replacement-token"
    );
    assert!(pass.is_currently_in_wallet().await?);
    events.assert_dispatched_times::<MobilePassAdded>(1);
    for _ in 0..2 {
        app.delete(registration(&pass.pass_serial))
            .header("Authorization", "ApplePass test-wallet-secret")
            .await
            .assert_ok();
    }
    assert!(!pass.is_currently_in_wallet().await?);
    events.assert_dispatched_times::<MobilePassRemoved>(1);
    Ok(())
}

#[laravel::test(app = create)]
async fn authentication_rejects_missing_wrong_and_cross_platform_credentials(
    app: Application,
) -> laravel::Result<()> {
    pass("apple", Platform::Apple).await?;
    pass("google", Platform::Google).await?;
    for token in ["", "Bearer test-wallet-secret", "ApplePass incorrect"] {
        app.post(registration("apple"))
            .header("Authorization", token)
            .json(json!({"pushToken": "x"}))
            .await
            .assert_status(401);
    }
    app.post(registration("google"))
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(404);
    app.post("/passkit/v1/devices/device-one/registrations/pass.other/apple")
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(404);
    app.post(registration("apple"))
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": ""}))
        .await
        .assert_status(422);
    assert!(
        DatabaseStore
            .registrations(DatabaseStore.find_serial("apple").await?.unwrap().id)
            .await?
            .is_empty()
    );
    Ok(())
}

#[laravel::test(app = per_pass_app)]
async fn per_pass_tokens_cannot_register_other_passes_and_legacy_fallback_is_scoped(
    app: Application,
) -> laravel::Result<()> {
    let mut modern = pass("modern", Platform::Apple).await?;
    let token = spatie_mobile_pass::apple::authentication_token(
        "modern",
        "test-wallet-secret",
        "test-application-key",
    )?;
    let mut content = modern.content.clone();
    content["authenticationToken"] = token.clone().into();
    DatabaseStore
        .update(&mut modern, content, json!({}), None)
        .await?;
    pass("legacy", Platform::Apple).await?;
    app.post(registration("modern"))
        .header("Authorization", format!("ApplePass {token}"))
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(201);
    app.post(registration("legacy"))
        .header("Authorization", format!("ApplePass {token}"))
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(401);
    app.post(registration("modern"))
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(401);
    app.post(registration("legacy"))
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(201);
    Ok(())
}

#[laravel::test(app = no_shared_app)]
async fn shared_secret_fallback_can_be_disabled(app: Application) -> laravel::Result<()> {
    pass("legacy", Platform::Apple).await?;
    app.post(registration("legacy"))
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(401);
    Ok(())
}

#[laravel::test(app = create)]
async fn polling_filters_device_type_and_timestamp(app: Application) -> laravel::Result<()> {
    let first = pass("first", Platform::Apple).await?;
    let second = pass("second", Platform::Apple).await?;
    let other = pass("other", Platform::Apple).await?;
    DatabaseStore
        .register(&first, "device-one", "one", "pass.test")
        .await?;
    DatabaseStore
        .register(&second, "device-one", "one", "pass.other")
        .await?;
    DatabaseStore
        .register(&other, "device-two", "two", "pass.test")
        .await?;
    app.get("/passkit/v1/devices/device-one/registrations/pass.test")
        .await
        .assert_ok()
        .assert_json_path("serialNumbers", json!(["first"]));
    app.get("/passkit/v1/devices/device-one/registrations/pass.test?passesUpdatedSince=2999-01-01T00%3A00%3A00Z")
        .await.assert_status(204);
    app.get("/passkit/v1/devices/device-one/registrations/pass.test?passesUpdatedSince=invalid")
        .await
        .assert_status(422);
    app.get("/passkit/v1/devices/unknown/registrations/pass.test")
        .await
        .assert_status(204);
    let associated = DatabaseStore.for_model("customer", 27).await?;
    assert_eq!(associated.len(), 3);
    assert!(DatabaseStore.for_model("customer", 28).await?.is_empty());
    Ok(())
}

#[laravel::test(app = create)]
async fn conditional_download_avoids_signing_and_unsigned_download_is_rejected(
    app: Application,
) -> laravel::Result<()> {
    let pass = pass("unchanged", Platform::Apple).await?;
    app.get("/passkit/v1/passes/pass.test/unchanged")
        .header("Authorization", "ApplePass test-wallet-secret")
        .header("If-Modified-Since", "Fri, 01 Jan 2100 00:00:00 GMT")
        .await
        .assert_status(304);
    app.get(format!("/passkit/v1/apple/{}/download", pass.id))
        .await
        .assert_status(403);
    let signed = pass.add_to_wallet_url().await?;
    assert!(signed.contains("signature="));
    Ok(())
}

#[derive(Debug, Default)]
struct RecordingActions {
    serials: Mutex<Vec<String>>,
}

#[async_trait]
impl WalletActions for RecordingActions {
    async fn create_google_object(
        &self,
        builder: &spatie_mobile_pass::google::GooglePassBuilder,
    ) -> laravel::Result<spatie_mobile_pass::google::GooglePassContent> {
        Ok(builder.compile()?)
    }

    async fn notify_apple_of_pass_update(&self, pass: &MobilePass) -> laravel::Result<()> {
        self.serials.lock().unwrap().push(pass.pass_serial.clone());
        Ok(())
    }
    async fn notify_google_of_pass_update(&self, pass: &MobilePass) -> laravel::Result<()> {
        self.serials.lock().unwrap().push(
            pass.content["googleObjectPayload"]["state"]
                .as_str()
                .unwrap()
                .into(),
        );
        Ok(())
    }
}

#[laravel::test(app = create)]
async fn jobs_reload_current_content_use_overridden_actions_and_skip_deleted_passes(
    app: Application,
) -> laravel::Result<()> {
    let actions = Arc::new(RecordingActions::default());
    app.swap_as(actions.clone() as Arc<dyn WalletActions>);
    let mut apple = pass("apple-job", Platform::Apple).await?;
    let mut google = pass("google-job", Platform::Google).await?;
    apple.expire().await?;
    google.expire().await?;
    assert_eq!(apple.content["voided"], true);
    assert!(apple.expired_at.is_some());
    assert!(
        chrono::DateTime::parse_from_rfc3339(apple.content["expirationDate"].as_str().unwrap())
            .is_ok()
    );
    assert_eq!(google.content["googleObjectPayload"]["state"], "EXPIRED");
    app.job(PushPassUpdateJob {
        mobile_pass_id: apple.id,
    })
    .await
    .assert_succeeded();
    app.job(PushPassUpdateJob {
        mobile_pass_id: google.id,
    })
    .await
    .assert_succeeded();
    app.job(PushPassUpdateJob {
        mobile_pass_id: laravel::str::Uuid::new_v4(),
    })
    .await
    .assert_succeeded();
    let serials = actions.serials.lock().unwrap();
    assert!(serials.iter().any(|serial| serial == "apple-job"));
    assert!(serials.iter().any(|serial| serial == "EXPIRED"));
    Ok(())
}

#[laravel::test(app = create)]
async fn google_object_creation_can_be_overridden_without_credentials(
    app: Application,
) -> laravel::Result<()> {
    use spatie_mobile_pass::google::{GooglePassBuilder, PassKind};
    app.swap_as(Arc::new(RecordingActions::default()) as Arc<dyn WalletActions>);
    let pass = spatie_mobile_pass::save_google(
        &GooglePassBuilder::new(PassKind::Generic, "3388")
            .set_class("members")
            .set_object_suffix("taylor")
            .set_header("Member"),
    )
    .await?;
    assert_eq!(pass.pass_serial, "3388.taylor");
    let stored = DatabaseStore
        .find_google_object("3388.taylor")
        .await?
        .unwrap();
    assert!(stored.is_google());
    assert_eq!(stored.content["googleClassId"], "3388.members");
    Ok(())
}

#[laravel::test(app = create)]
async fn verified_google_events_track_wallet_state_without_touching_other_objects(
    _app: Application,
) -> laravel::Result<()> {
    let google = pass("google-event", Platform::Google).await?;
    let actions = spatie_mobile_pass::DefaultWalletActions;
    let events = laravel::event::fake();
    assert!(!google.is_currently_in_wallet().await?);
    actions
        .handle_google_callback(json!({"objectId": "issuer.google-event", "eventType": "save"}))
        .await?;
    assert!(google.is_currently_in_wallet().await?);
    actions
        .handle_google_callback(json!({"objectId": "issuer.unknown", "eventType": "save"}))
        .await?;
    actions
        .handle_google_callback(json!({"objectId": "issuer.google-event", "eventType": "del"}))
        .await?;
    assert!(!google.is_currently_in_wallet().await?);
    events.assert_dispatched_times::<MobilePassAdded>(1);
    events.assert_dispatched_times::<MobilePassRemoved>(1);
    Ok(())
}

#[laravel::test(app = create)]
async fn callbacks_reject_forgery_and_logs_emit_diagnostics(app: Application) {
    let events = laravel::event::fake();
    app.post("/passkit/v1/google/callbacks")
        .json(json!({"objectId": "issuer.stolen", "eventType": "save"}))
        .await
        .assert_status(401);
    app.post("/passkit/v1/log")
        .json(json!({"logs": ["invalid pass", "network failure"]}))
        .await
        .assert_ok();
    events.assert_dispatched_where::<AppleMobilePassLogsReceived>(|event| {
        event.logs == ["invalid pass", "network failure"]
    });
    events.assert_not_dispatched::<MobilePassAdded>();
}

#[laravel::test]
async fn routes_can_be_prefixed_and_final_config_is_used() {
    let app = configure()
        .with_env("MOBILE_PASS_ROUTE_PREFIX", "/wallet")
        .with_config(|config, _| {
            config.section_mut::<Config>().google_issuer_id = "configured-issuer".into();
        })
        .create();
    assert_eq!(
        app.config().section::<Config>().google_issuer_id,
        "configured-issuer"
    );
    app.post("/wallet/passkit/v1/log")
        .json(json!({"logs": []}))
        .await
        .assert_ok();
    app.post("/passkit/v1/log")
        .json(json!({"logs": []}))
        .await
        .assert_status(404);
}

#[laravel::test(app = signed_app)]
async fn saved_pass_downloads_and_personalization_round_trip(
    app: Application,
) -> laravel::Result<()> {
    let builder = ApplePassBuilder::generic()
        .serial_number("signed-member")
        .description("Membership")
        .image(
            ImageType::Icon,
            Image::new(
                concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/apple/icon.png"),
                None,
                None,
            )?,
        )
        .add_field(FieldType::Primary, "balance", "125")
        .nfc(spatie_mobile_pass::apple::NfcPayload::new(
            "member-id",
            "synthetic-test-key",
        ))
        .personalization(Personalization::new("Join", [PersonalizationField::Name]));
    let mut pass = spatie_mobile_pass::save_apple(builder).await?;
    assert_eq!(
        pass.content["webServiceURL"],
        "https://example.test/passkit"
    );
    let bytes = pass.generate().await?;
    assert!(bytes.starts_with(b"PK"));
    app.get(pass.add_to_wallet_url().await?)
        .await
        .assert_ok()
        .assert_header("content-type", "application/vnd.apple.pkpass");
    let events = laravel::event::fake();
    let response = app.post("/passkit/v1/passes/pass.test/signed-member/personalize")
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"personalizationToken": "signed-enrollment-token", "requiredPersonalizationInfo": {"name": "Taylor"}}))
        .await;
    response
        .assert_ok()
        .assert_header("content-type", "application/octet-stream");
    let record = DatabaseStore.personalization(pass.id).await?.unwrap();
    assert_eq!(
        record.personalization_token.as_deref(),
        Some("signed-enrollment-token")
    );
    assert_eq!(record.submitted_info.unwrap()["name"], "Taylor");
    assert!(record.personalized_at.is_some());
    events.assert_dispatched_times::<spatie_mobile_pass::events::PassPersonalized>(1);
    pass.update_field(
        "balance",
        "250",
        Some("Balance changed to %@"),
        Some("Points"),
    )
    .await?;
    let stored = DatabaseStore.find(pass.id).await?.unwrap();
    assert_eq!(
        stored.content["generic"]["primaryFields"][0]["value"],
        "250"
    );
    pass.attach_to("account", 42).await?;
    assert_eq!(DatabaseStore.for_model("account", 42).await?[0].id, pass.id);
    assert!(DatabaseStore.for_model("customer", 27).await?.is_empty());
    Ok(())
}

#[derive(Debug)]
struct MissingStore;

#[async_trait]
impl PassStore for MissingStore {
    async fn find_serial(&self, _: &str) -> laravel::Result<Option<MobilePass>> {
        Ok(None)
    }
}

#[laravel::test(app = create)]
async fn application_store_override_reaches_protocol_routes(
    app: Application,
) -> laravel::Result<()> {
    pass("hidden-by-custom-store", Platform::Apple).await?;
    app.swap_as(Arc::new(MissingStore) as Arc<dyn PassStore>);
    app.post(registration("hidden-by-custom-store"))
        .header("Authorization", "ApplePass test-wallet-secret")
        .json(json!({"pushToken": "x"}))
        .await
        .assert_status(404);
    Ok(())
}

#[laravel::test]
async fn disabling_routes_removes_protocol_endpoints() {
    let app = configure().with_env("MOBILE_PASS_ROUTES", "false").create();
    app.post("/passkit/v1/log")
        .json(json!({"logs": []}))
        .await
        .assert_status(404);
}

#[laravel::test]
async fn committed_model_changes_dispatch_the_configured_update_job() -> laravel::Result<()> {
    let app = base_configure()
        .with_env("MOBILE_PASS_QUEUE_CONNECTION", "sync")
        .with_env("MOBILE_PASS_QUEUE_NAME", "wallet-updates")
        .create();
    app.command("migrate --force").await.assert_successful();
    app.scope(async || {
        let queue = laravel::queue::fake();
        let mut pass = pass("automatic-update", Platform::Apple).await?;
        queue.assert_nothing_pushed();
        pass.expire().await?;
        queue.assert_pushed_where::<PushPassUpdateJob>(|job| {
            job.mobile_pass_id == pass.id
                && job.queue() == "wallet-updates"
                && job.connection() == "sync"
        });
        queue.assert_pushed_times::<PushPassUpdateJob>(1);
        Ok::<(), laravel::Error>(())
    })
    .await
}

#[laravel::test]
async fn apns_removes_only_gone_registration_and_propagates_other_failures() -> laravel::Result<()>
{
    use std::{
        io::{Read, Write},
        net::TcpListener,
        time::Duration,
    };
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let endpoint = format!("http://{}/3/device", listener.local_addr()?);
    let server = std::thread::spawn(move || {
        let mut requests = Vec::new();
        for status in ["410 Gone", "503 Service Unavailable"] {
            let (mut connection, _) = listener.accept().unwrap();
            connection
                .set_read_timeout(Some(Duration::from_secs(15)))
                .unwrap();
            let mut request = Vec::new();
            loop {
                let mut bytes = [0; 4096];
                let count = connection.read(&mut bytes).unwrap();
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&bytes[..count]);
                if request.ends_with(b"\r\n\r\n{}") {
                    break;
                }
            }
            requests.push(String::from_utf8(request).unwrap());
            write!(
                connection,
                "HTTP/1.1 {status}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
            )
            .unwrap();
        }
        requests
    });
    let app = signed_configure()
        .with_config(move |config, _| {
            config.section_mut::<Config>().apple_push_base_url = endpoint;
        })
        .create();
    app.scope(async || {
        let first = pass("push-one", Platform::Apple).await?;
        let other = pass("push-two", Platform::Apple).await?;
        DatabaseStore
            .register(&first, "device-one", "push-token", "pass.test")
            .await?;
        DatabaseStore
            .register(&other, "device-one", "push-token", "pass.test")
            .await?;
        let actions = spatie_mobile_pass::DefaultWalletActions;
        actions.notify_apple_of_pass_update(&first).await?;
        assert!(DatabaseStore.registrations(first.id).await?.is_empty());
        assert_eq!(DatabaseStore.registrations(other.id).await?.len(), 1);
        assert!(actions.notify_apple_of_pass_update(&other).await.is_err());
        assert_eq!(DatabaseStore.registrations(other.id).await?.len(), 1);
        Ok::<(), laravel::Error>(())
    })
    .await?;
    for request in server.join().unwrap() {
        assert!(request.starts_with("POST /3/device/push-token HTTP/1.1\r\n"));
        assert!(request.to_lowercase().contains("apns-topic: pass.test\r\n"));
        assert!(request.ends_with("\r\n\r\n{}"));
    }
    Ok(())
}

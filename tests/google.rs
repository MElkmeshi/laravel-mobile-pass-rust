//! Public Google Wallet payload, HTTP and cryptographic authentication tests.

use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use openssl::{
    ec::{EcGroup, EcKey},
    hash::MessageDigest,
    nid::Nid,
    pkey::{PKey, Private},
    rsa::Rsa,
    sign::{Signer, Verifier},
};
use serde_json::{Value, json};
use spatie_mobile_pass::google::*;

fn credentials_json() -> Vec<u8> {
    let key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
    serde_json::to_vec(&json!({"client_email": "wallet@example.test", "private_key": String::from_utf8(key.private_key_to_pem_pkcs8().unwrap()).unwrap()})).unwrap()
}

fn credentials() -> GoogleCredentials {
    GoogleCredentials::from_json("3388", &credentials_json()).unwrap()
}

#[test]
fn loads_raw_base64_and_path_credentials_with_inline_precedence() {
    let raw = credentials_json();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file!());
    let path = source
        .parent()
        .unwrap()
        .join("fixtures/google/service-account.json");
    let inline = GoogleCredentials::load(
        "3388",
        Some(std::str::from_utf8(&raw).unwrap()),
        Some(std::path::Path::new("/missing-service-account.json")),
    )
    .unwrap();
    let encoded = GoogleCredentials::load("3388", Some(&STANDARD.encode(&raw)), None).unwrap();
    let from_file = GoogleCredentials::load("3388", None, Some(&path)).unwrap();
    assert_eq!(from_file.client_email(), "synthetic-test@example.test");
    assert_eq!(
        (inline.client_email(), encoded.issuer_id()),
        ("wallet@example.test", "3388")
    );
    assert!(GoogleCredentials::load("3388", None, None).is_err());
    assert!(GoogleCredentials::from_json("3388", br#"{"client_email":"test"}"#).is_err());
    assert!(!format!("{inline:?}").contains("PRIVATE KEY"));
}

#[test]
fn validates_nested_module_localization_and_flight_fields() {
    for fields in [
        json!({"linksModuleData":{"uris":[{"description":false}]}}),
        json!({"header":{"translatedValues":[{"language":42}]}}),
        json!({"flightHeader":{"carrier":{"airlineCode":42}}}),
        json!({"venue":{"address":{"defaultValue":{"value":42}}}}),
    ] {
        let mut payload = fields;
        payload["id"] = json!("3388.class");
        assert!(validate_payload(PassKind::Generic, true, &payload).is_err());
    }
}

#[test]
fn hydrates_legacy_plain_text_and_retains_translations_on_review_reset() {
    let class = GooglePassClass::from_payload(PassKind::Offer, json!({
        "id":"3388.sale", "title":"Sale", "reviewStatus":"APPROVED",
        "localizedProvider":{"defaultValue":{"language":"en","value":"Shop"},"translatedValues":[{"language":"nl","value":"Winkel"}]}
    })).unwrap();
    let payload = class.compile().unwrap();
    assert_eq!(
        payload["localizedTitle"],
        json!({"defaultValue":{"language":"en-US","value":"Sale"}})
    );
    assert_eq!(
        payload["localizedProvider"]["translatedValues"][0]["value"],
        "Winkel"
    );
    assert_eq!(payload["reviewStatus"], "UNDER_REVIEW");
}

fn decode_and_verify_jwt(jwt: &str, public: &[u8]) -> Value {
    let parts: Vec<_> = jwt.split('.').collect();
    let key = PKey::public_key_from_pem(public).unwrap();
    let mut verifier = Verifier::new(MessageDigest::sha256(), &key).unwrap();
    verifier
        .update(format!("{}.{}", parts[0], parts[1]).as_bytes())
        .unwrap();
    assert!(
        verifier
            .verify(&URL_SAFE_NO_PAD.decode(parts[2]).unwrap())
            .unwrap()
    );
    let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
    assert_eq!(header["alg"], "RS256");
    serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap()
}

#[test]
fn signs_real_rs256_save_and_oauth_assertion_jwts() {
    let credentials = credentials();
    let public = credentials.public_key_pem().unwrap();
    let signer =
        GoogleJwtSigner::new(credentials).with_origins(vec!["https://example.test".into()]);
    let payload = json!({"eventTicketObjects": [{"id": "3388.ticket"}]});
    let jwt = signer.sign_save_url_jwt_at(&payload, 1700000000).unwrap();
    let claims = decode_and_verify_jwt(&jwt, &public);
    assert_eq!(
        claims,
        json!({"iss":"wallet@example.test", "aud":"google", "typ":"savetowallet", "iat":1700000000, "origins":["https://example.test"], "payload": payload})
    );
    let assertion = signer.sign_assertion_jwt_at(1700000000).unwrap();
    assert_eq!(
        decode_and_verify_jwt(&assertion, &public),
        json!({"iss":"wallet@example.test", "aud":"https://oauth2.googleapis.com/token", "scope":"https://www.googleapis.com/auth/wallet_object.issuer", "iat":1700000000, "exp":1700003600})
    );
}

#[test]
fn preserves_php_database_content_shape_and_save_url_object_reference() {
    let content = GooglePassBuilder::new(PassKind::Generic, "3388")
        .set_class("members")
        .set_object_suffix("jane")
        .set_header("Member")
        .set_expiry_notification_enabled(false)
        .compile()
        .unwrap();
    assert_eq!(
        serde_json::to_value(&content).unwrap(),
        json!({
            "googleClassType": "genericClass", "googleObjectId": "3388.jane", "googleClassId":"3388.members",
            "googleObjectPayload": {"id":"3388.jane", "classId":"3388.members", "state":"ACTIVE", "header":{"defaultValue":{"language":"en-US","value":"Member"}}, "notifications":{"expiryNotification":{"enableNotification":false}}}
        })
    );
    assert_eq!(
        content.save_url_payload().unwrap(),
        json!({"genericObjects":[{"id":"3388.jane"}]})
    );
    let signer = GoogleJwtSigner::new(credentials());
    assert!(
        signer
            .save_url(&content)
            .unwrap()
            .starts_with("https://pay.google.com/gp/v/save/ey")
    );
}

#[test]
fn compiles_all_object_families_and_stable_generated_ids() {
    let cases = [
        (
            GooglePassBuilder::new(PassKind::Loyalty, "3388")
                .set_account_id("A42")
                .set_account_name("Jane")
                .set_balance_micros(0)
                .set_balance_string("0 points")
                .set_balance_label("Points")
                .set_secondary_balance_string("Gold")
                .set_secondary_balance_label("Tier"),
            "loyaltyObject",
            json!({"accountId":"A42", "accountName":"Jane", "loyaltyPoints":{"balance":{"micros":0,"string":"0 points"},"label":"Points"},"secondaryLoyaltyPoints":{"balance":{"string":"Gold"},"label":"Tier"}}),
        ),
        (
            GooglePassBuilder::new(PassKind::Offer, "3388")
                .set_title("Sale")
                .set_redemption_code("SAVE20"),
            "offerObject",
            json!({"title":"Sale","redemptionCode":"SAVE20"}),
        ),
        (
            GooglePassBuilder::new(PassKind::EventTicket, "3388")
                .set_attendee_name("Jane")
                .set_section(LocalizedString::new("Floor", "en").add_translation("nl", "Vloer"))
                .set_row("8")
                .set_seat("22"),
            "eventTicketObject",
            json!({"ticketHolderName":"Jane","seatInfo":{"section":{"defaultValue":{"language":"en","value":"Floor"},"translatedValues":[{"language":"nl","value":"Vloer"}]},"row":{"defaultValue":{"language":"en-US","value":"8"}},"seat":{"defaultValue":{"language":"en-US","value":"22"}}}}),
        ),
        (
            GooglePassBuilder::new(PassKind::Boarding, "3388")
                .set_passenger_name("Jane")
                .set_seat_number("12A")
                .set_confirmation_code("XYZ"),
            "flightObject",
            json!({"passengerName":"Jane","boardingAndSeatingInfo":{"seatNumber":"12A"},"reservationInfo":{"confirmationCode":"XYZ"}}),
        ),
    ];
    for (builder, resource, expected) in cases {
        let builder = builder.set_class("class");
        let first = builder.compile().unwrap();
        assert_eq!(
            first.google_object_id,
            builder.compile().unwrap().google_object_id
        );
        assert_eq!(first.object_resource().unwrap(), resource);
        for (key, value) in expected.as_object().unwrap() {
            assert_eq!(first.google_object_payload[key], *value, "{resource}.{key}");
        }
    }
    assert!(
        GooglePassBuilder::new(PassKind::Generic, "3388")
            .compile()
            .is_err()
    );
}

#[test]
fn compiles_class_localizations_modules_images_and_review_status() {
    let class = GooglePassClass::new(PassKind::Loyalty, "3388", "club")
        .set_program_name(LocalizedString::new("Club", "en-US").add_translation("nl", "Kring"))
        .set_program_logo_url("https://cdn.test/logo.png")
        .set_hero_image_url("https://cdn.test/hero.png")
        .set_rewards_tier("Gold")
        .set_rewards_tier_label("Tier")
        .set_account_name_label("Member")
        .set_account_id_label("Number")
        .add_location(37.0, -122.0)
        .add_link("tel:+32123", None)
        .add_link("https://example.test", Some("Visit"))
        .add_text_module("Hours", "9 to 5", Some("hours"))
        .add_image_module("https://cdn.test/promo.png", Some("promo"));
    let payload = class.compile().unwrap();
    assert_eq!(payload["programName"], "Club");
    assert_eq!(
        payload["localizedProgramName"]["translatedValues"][0]["value"],
        "Kring"
    );
    assert_eq!(payload["reviewStatus"], "UNDER_REVIEW");
    assert_eq!(
        payload["imageModulesData"][0]["mainImage"]["sourceUri"]["uri"],
        "https://cdn.test/promo.png"
    );
    assert!(
        payload["linksModuleData"]["uris"][0]
            .get("description")
            .is_none()
    );
    let hydrated = GooglePassClass::from_payload(PassKind::Loyalty, payload.clone()).unwrap();
    assert_eq!(hydrated.compile().unwrap(), payload);
}

#[test]
fn compiles_all_class_families_and_rejects_missing_required_fields() {
    let date = chrono::DateTime::parse_from_rfc3339("2026-12-16T19:00:00+01:00").unwrap();
    let generic = GooglePassClass::new(PassKind::Generic, "3388", "generic")
        .set_card_title("Card")
        .set_subheader("Gold")
        .set_header("Member")
        .set_issuer_name("Spatie")
        .set_background_color("#ffffff")
        .set_logo_url("https://cdn.test/logo.png")
        .compile()
        .unwrap();
    assert_eq!(generic["header"]["defaultValue"]["value"], "Member");
    let event = GooglePassClass::new(PassKind::EventTicket, "3388", "event")
        .set_event_name("Concert")
        .set_venue_name("Hall")
        .set_venue_address("Main Street")
        .set_start_date(date)
        .compile()
        .unwrap();
    assert_eq!(event["dateTime"]["start"], "2026-12-16T19:00:00+01:00");
    let flight = GooglePassClass::new(PassKind::Boarding, "3388", "flight")
        .set_airline_code("BA")
        .set_flight_number("123")
        .set_origin_airport_code("LHR")
        .set_destination_airport_code("BRU")
        .set_local_scheduled_departure_date_time(date)
        .compile()
        .unwrap();
    assert_eq!(
        flight["flightHeader"],
        json!({"carrier":{"airlineCode":"BA"},"flightNumber":"123"})
    );
    let offer = GooglePassClass::new(PassKind::Offer, "3388", "offer")
        .set_title("Sale")
        .set_redemption_channel("ONLINE")
        .set_provider("Shop")
        .set_details("20% off")
        .set_fine_print("Terms apply")
        .compile()
        .unwrap();
    assert_eq!(offer["localizedTitle"]["defaultValue"]["value"], "Sale");
    for kind in [PassKind::Offer, PassKind::Loyalty, PassKind::EventTicket] {
        assert!(
            GooglePassClass::new(kind, "3388", "class")
                .compile()
                .is_err()
        );
    }
    assert!(
        validate_payload(
            PassKind::Generic,
            false,
            &json!({"id":"3388.a","classId":"3388.b","barcode":"not-an-array"})
        )
        .is_err()
    );
    assert!(
        validate_payload(
            PassKind::Generic,
            true,
            &json!({"id":"3388.a","textModulesData":[{"header":false}]})
        )
        .is_err()
    );
}

#[test]
fn omits_empty_modules_but_preserves_zero_false_and_empty_strings() {
    let payload = GooglePassBuilder::new(PassKind::Generic, "3388")
        .set_class("class")
        .set_header("")
        .set_expiry_notification_enabled(false)
        .field("heroImage", Value::Null)
        .compile()
        .unwrap()
        .google_object_payload;
    assert!(payload.get("textModulesData").is_none());
    assert!(payload.get("heroImage").is_none());
    assert_eq!(payload["header"]["defaultValue"]["value"], "");
    assert_eq!(
        payload["notifications"]["expiryNotification"]["enableNotification"],
        false
    );
}

#[test]
fn translates_all_barcodes_and_escapes_wifi_reserved_characters() {
    for (format, expected) in [
        (BarcodeType::Qr, "QR_CODE"),
        (BarcodeType::Pdf417, "PDF_417"),
        (BarcodeType::Aztec, "AZTEC"),
        (BarcodeType::Code128, "CODE_128"),
        (BarcodeType::Code39, "CODE_39"),
        (BarcodeType::Codabar, "CODABAR"),
        (BarcodeType::Ean13, "EAN_13"),
    ] {
        let content = GooglePassBuilder::new(PassKind::Generic, "3388")
            .set_class("class")
            .set_barcode(format, "value", None)
            .compile()
            .unwrap();
        assert_eq!(
            content.google_object_payload["barcode"],
            json!({"type":expected,"value":"value"})
        );
    }
    let content = GooglePassBuilder::new(PassKind::Generic, "3388")
        .set_class("class")
        .set_wifi_barcode("Guest;A", Some("a:b\\c"), true, None)
        .compile()
        .unwrap();
    assert_eq!(
        content.google_object_payload["barcode"],
        json!({"type":"QR_CODE","value":"WIFI:S:Guest\\;A;T:WPA;P:a\\:b\\\\c;H:true;;","alternateText":"Guest;A"})
    );
}

#[derive(Debug)]
struct Captured {
    first_line: String,
    headers: String,
    body: Vec<u8>,
}

fn server(
    responses: Vec<(u16, Value)>,
) -> (String, Arc<Mutex<Vec<Captured>>>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let captured = Arc::new(Mutex::new(Vec::new()));
    let requests = captured.clone();
    let handle = thread::spawn(move || {
        for (status, response) in responses {
            let (mut socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let mut bytes = Vec::new();
            let header_end = loop {
                let mut chunk = [0; 4096];
                let count = socket.read(&mut chunk).unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&chunk[..count]);
                if let Some(position) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
                    break position + 4;
                }
            };
            let headers = String::from_utf8(bytes[..header_end].to_vec()).unwrap();
            let length = headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .map(|(_, value)| value.trim().parse::<usize>().unwrap())
                .unwrap_or(0);
            while bytes.len() < header_end + length {
                let mut chunk = [0; 4096];
                let count = socket.read(&mut chunk).unwrap();
                assert!(count > 0);
                bytes.extend_from_slice(&chunk[..count]);
            }
            requests.lock().unwrap().push(Captured {
                first_line: headers.lines().next().unwrap().into(),
                headers,
                body: bytes[header_end..header_end + length].to_vec(),
            });
            let response = response.to_string();
            write!(socket,"HTTP/1.1 {status} Status\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",response.len()).unwrap();
        }
    });
    (address, captured, handle)
}

fn client(base: &str) -> GoogleWalletClient {
    GoogleWalletClient::with_access_token(reqwest::Client::new(), base, "test-token")
}

#[tokio::test]
async fn creates_objects_and_patches_conflicts_with_bearer_authorization() {
    let (base, requests, handle) = server(vec![
        (409, json!({"error":"exists"})),
        (200, json!({"id":"3388.jane"})),
    ]);
    let content = GooglePassBuilder::new(PassKind::Boarding, "3388")
        .set_class("flight")
        .set_object_suffix("jane")
        .set_passenger_name("Jane")
        .save(&client(&base))
        .await
        .unwrap();
    handle.join().unwrap();
    let requests = requests.lock().unwrap();
    assert_eq!(requests[0].first_line, "POST /flightObject HTTP/1.1");
    assert_eq!(
        requests[1].first_line,
        "PATCH /flightObject/3388.jane HTTP/1.1"
    );
    assert!(
        requests[0]
            .headers
            .to_lowercase()
            .contains("authorization: bearer test-token")
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[1].body).unwrap(),
        content.google_object_payload
    );
}

#[tokio::test]
async fn retries_server_errors_but_never_retries_client_errors() {
    let (base, requests, handle) = server(vec![
        (503, json!({})),
        (503, json!({})),
        (200, json!({"id":"3388.a"})),
        (403, json!({"error":"denied"})),
    ]);
    let client = client(&base);
    assert_eq!(
        client.get_class("genericClass", "3388.a").await.unwrap()["id"],
        "3388.a"
    );
    assert!(matches!(
        client.get_class("genericClass", "3388.b").await,
        Err(Error::Request { status: 403, .. })
    ));
    handle.join().unwrap();
    assert_eq!(requests.lock().unwrap().len(), 4);
}

#[tokio::test]
async fn lists_hydrates_finds_retires_and_updates_stored_content() {
    let (base, requests, handle) = server(vec![
        (
            200,
            json!({"resources":[{"id":"3388.a","header":{"defaultValue":{"language":"en","value":"A"}}}]}),
        ),
        (404, json!({})),
        (200, json!({})),
        (200, json!({})),
    ]);
    let client = client(&base);
    let classes = GooglePassClass::all(&client, PassKind::Generic, "3388")
        .await
        .unwrap();
    assert_eq!(classes[0].id(), "3388.a");
    assert!(
        GooglePassClass::find(&client, PassKind::Generic, "3388", "missing")
            .await
            .unwrap()
            .is_none()
    );
    classes[0].retire(&client).await.unwrap();
    let content = GooglePassBuilder::new(PassKind::Generic, "3388")
        .set_class("class")
        .set_object_suffix("object")
        .compile()
        .unwrap();
    client.update_content(&content).await.unwrap();
    handle.join().unwrap();
    let requests = requests.lock().unwrap();
    assert_eq!(
        requests[0].first_line,
        "GET /genericClass?issuerId=3388 HTTP/1.1"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[2].body).unwrap(),
        json!({"reviewStatus":"REJECTED"})
    );
    assert_eq!(
        requests[3].first_line,
        "PATCH /genericObject/3388.object HTTP/1.1"
    );
}

#[tokio::test]
async fn exchanges_a_signed_assertion_and_caches_token_across_clones() {
    let (base, requests, handle) = server(vec![(
        200,
        json!({"access_token":"ya29.test", "expires_in":3600}),
    )]);
    let signer = GoogleJwtSigner::new(credentials())
        .with_http(reqwest::Client::new(), format!("{base}/token"));
    assert_eq!(signer.access_token().await.unwrap(), "ya29.test");
    assert_eq!(signer.clone().access_token().await.unwrap(), "ya29.test");
    handle.join().unwrap();
    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(String::from_utf8_lossy(&requests[0].body).contains("assertion=ey"));
    assert!(
        requests[0]
            .headers
            .contains("application/x-www-form-urlencoded")
    );
}

fn ec_key() -> PKey<Private> {
    PKey::from_ec_key(
        EcKey::generate(&EcGroup::from_curve_name(Nid::X9_62_PRIME256V1).unwrap()).unwrap(),
    )
    .unwrap()
}

fn sign_parts(key: &PKey<Private>, parts: &[&str]) -> String {
    let mut message = Vec::new();
    for part in parts {
        message.extend_from_slice(&(part.len() as u32).to_le_bytes());
        message.extend_from_slice(part.as_bytes());
    }
    let mut signer = Signer::new(MessageDigest::sha256(), key).unwrap();
    signer.update(&message).unwrap();
    STANDARD.encode(signer.sign_to_vec().unwrap())
}

fn callback(
    root: &PKey<Private>,
    intermediate: &PKey<Private>,
    recipient: &str,
    message: &Value,
    expiration: i64,
) -> Value {
    let signed_key = json!({"keyValue":STANDARD.encode(intermediate.public_key_to_der().unwrap()), "keyExpiration":expiration.to_string()}).to_string();
    let signed_message = message.to_string();
    json!({"protocolVersion":CALLBACK_PROTOCOL,
        "intermediateSigningKey":{"signedKey":signed_key,"signatures":[sign_parts(root,&["GooglePayPasses",CALLBACK_PROTOCOL,&signed_key])]},
        "signedMessage":signed_message,"signature":sign_parts(intermediate,&["GooglePayPasses",recipient,CALLBACK_PROTOCOL,&signed_message])})
}

fn root_key(key: &PKey<Private>, expiration: i64) -> RootKey {
    RootKey {
        key_value: STANDARD.encode(key.public_key_to_der().unwrap()),
        protocol_version: CALLBACK_PROTOCOL.into(),
        key_expiration: Some(expiration),
    }
}

#[test]
fn verifies_real_ecv2_signatures_and_exposes_only_authenticated_claims() {
    let root = ec_key();
    let intermediate = ec_key();
    let message = json!({"objectId":"3388.日本語", "eventType":"save", "nonce":"nonce"});
    let envelope = callback(&root, &intermediate, "3388", &message, 2000);
    let verified = verify_callback_with_keys(
        &serde_json::to_vec(&envelope).unwrap(),
        "3388",
        &[root_key(&root, 3000)],
        1000,
    )
    .unwrap();
    assert_eq!(verified.claims(), &message);
    assert_eq!(verified.object_id(), Some("3388.日本語"));
    assert_eq!(verified.event(), Some(CallbackEvent::Save));
    assert_eq!(CallbackEvent::Remove.as_str(), "remove");
}

#[test]
fn rejects_tampered_message_intermediate_signature_and_untrusted_root() {
    let root = ec_key();
    let intermediate = ec_key();
    let original = callback(
        &root,
        &intermediate,
        "3388",
        &json!({"eventType":"save"}),
        2000,
    );
    for field in ["signedMessage", "signature"] {
        let mut tampered = original.clone();
        tampered[field] = json!("tampered");
        assert!(
            verify_callback_with_keys(
                &serde_json::to_vec(&tampered).unwrap(),
                "3388",
                &[root_key(&root, 3000)],
                1000
            )
            .is_err()
        );
    }
    let mut tampered = original.clone();
    tampered["intermediateSigningKey"]["signedKey"] = json!("tampered");
    assert!(
        verify_callback_with_keys(
            &serde_json::to_vec(&tampered).unwrap(),
            "3388",
            &[root_key(&root, 3000)],
            1000
        )
        .is_err()
    );
    assert!(
        verify_callback_with_keys(
            &serde_json::to_vec(&original).unwrap(),
            "3388",
            &[root_key(&ec_key(), 3000)],
            1000
        )
        .is_err()
    );
}

#[test]
fn rejects_expired_intermediate_and_root_keys_at_the_exact_boundary() {
    let root = ec_key();
    let intermediate = ec_key();
    let expired = callback(&root, &intermediate, "3388", &json!({}), 1000);
    assert!(
        verify_callback_with_keys(
            &serde_json::to_vec(&expired).unwrap(),
            "3388",
            &[root_key(&root, 3000)],
            1000
        )
        .is_err()
    );
    let valid = callback(&root, &intermediate, "3388", &json!({}), 2000);
    assert!(
        verify_callback_with_keys(
            &serde_json::to_vec(&valid).unwrap(),
            "3388",
            &[root_key(&root, 1000)],
            1000
        )
        .is_err()
    );
}

#[test]
fn rejects_wrong_recipient_unsupported_protocol_and_malformed_envelopes() {
    let root = ec_key();
    let intermediate = ec_key();
    let envelope = callback(&root, &intermediate, "other-issuer", &json!({}), 2000);
    assert!(
        verify_callback_with_keys(
            &serde_json::to_vec(&envelope).unwrap(),
            "3388",
            &[root_key(&root, 3000)],
            1000
        )
        .is_err()
    );
    for body in [
        b"not-json".as_slice(),
        b"{}",
        b"[]",
        b"null",
        br#"{"protocolVersion":"ECv1"}"#,
    ] {
        assert!(verify_callback_with_keys(body, "3388", &[], 1000).is_err());
    }
    assert!(
        verify_callback_with_keys(&serde_json::to_vec(&envelope).unwrap(), "", &[], 1000).is_err()
    );
}

#[test]
fn rejects_expired_message_and_explicit_recipient_mismatch_when_present() {
    let root = ec_key();
    let intermediate = ec_key();
    for claims in [
        json!({"messageExpiration":"1000"}),
        json!({"recipientId":"other-issuer"}),
    ] {
        let envelope = callback(&root, &intermediate, "3388", &claims, 2000);
        assert!(
            verify_callback_with_keys(
                &serde_json::to_vec(&envelope).unwrap(),
                "3388",
                &[root_key(&root, 3000)],
                1000
            )
            .is_err()
        );
    }
}

#[test]
fn accepts_any_valid_signature_and_skips_expired_or_wrong_protocol_roots() {
    let root = ec_key();
    let intermediate = ec_key();
    let mut envelope = callback(
        &root,
        &intermediate,
        "3388",
        &json!({"eventType":"del"}),
        2000,
    );
    envelope["intermediateSigningKey"]["signatures"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!("invalid-base64"));
    let mut wrong_protocol = root_key(&root, 3000);
    wrong_protocol.protocol_version = "ECv1".into();
    let roots = [root_key(&root, 1000), wrong_protocol, root_key(&root, 3000)];
    assert_eq!(
        verify_callback_with_keys(
            &serde_json::to_vec(&envelope).unwrap(),
            "3388",
            &roots,
            1000
        )
        .unwrap()
        .event(),
        Some(CallbackEvent::Remove)
    );
}

#[tokio::test]
async fn fetches_and_caches_root_keys_without_refetching_on_forged_signatures() {
    let now = chrono::Utc::now().timestamp_millis();
    let root = ec_key();
    let intermediate = ec_key();
    let roots = json!({"keys":[{"keyValue":STANDARD.encode(root.public_key_to_der().unwrap()),"protocolVersion":CALLBACK_PROTOCOL,"keyExpiration":(now+86400000).to_string()}]});
    let (base, requests, handle) = server(vec![(200, roots)]);
    let verifier = GoogleCallbackVerifier::new("3388").with_http(reqwest::Client::new(), base);
    let envelope = callback(
        &root,
        &intermediate,
        "3388",
        &json!({"objectId":"3388.a","eventType":"save"}),
        now + 3600000,
    );
    assert_eq!(
        verifier
            .verify(&serde_json::to_vec(&envelope).unwrap())
            .await
            .unwrap()
            .object_id(),
        Some("3388.a")
    );
    handle.join().unwrap();
    let mut forged = envelope.clone();
    forged["signature"] = json!("tampered");
    assert!(
        verifier
            .verify(&serde_json::to_vec(&forged).unwrap())
            .await
            .is_err()
    );
    assert!(
        verifier
            .clone()
            .verify(&serde_json::to_vec(&envelope).unwrap())
            .await
            .is_ok()
    );
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn rejects_root_endpoint_failures_after_two_attempts() {
    let now = chrono::Utc::now().timestamp_millis();
    let root = ec_key();
    let intermediate = ec_key();
    let envelope = callback(&root, &intermediate, "3388", &json!({}), now + 3600000);
    let (base, requests, handle) = server(vec![(503, json!({})), (503, json!({}))]);
    let verifier = GoogleCallbackVerifier::new("3388").with_http(reqwest::Client::new(), base);
    assert!(
        verifier
            .verify(&serde_json::to_vec(&envelope).unwrap())
            .await
            .is_err()
    );
    handle.join().unwrap();
    assert_eq!(requests.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn updates_approved_classes_with_under_review_after_insert_conflict() {
    let (base, requests, handle) = server(vec![
        (409, json!({"error":"exists"})),
        (200, json!({"id":"3388.member"})),
    ]);
    let class = GooglePassClass::from_payload(
        PassKind::Generic,
        json!({
            "id":"3388.member", "reviewStatus":"APPROVED", "issuerName":"Spatie"
        }),
    )
    .unwrap();
    class.save(&client(&base)).await.unwrap();
    handle.join().unwrap();
    let requests = requests.lock().unwrap();
    assert_eq!(
        requests[1].first_line,
        "PATCH /genericClass/3388.member HTTP/1.1"
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[1].body).unwrap()["reviewStatus"],
        "UNDER_REVIEW"
    );
}

#[tokio::test]
async fn refreshes_expired_roots_but_never_refreshes_usable_untrusted_roots() {
    let now = chrono::Utc::now().timestamp_millis();
    let root = ec_key();
    let intermediate = ec_key();
    let envelope = serde_json::to_vec(&callback(
        &root,
        &intermediate,
        "3388",
        &json!({}),
        now + 3600000,
    ))
    .unwrap();
    let (base, requests, handle) = server(vec![(
        200,
        json!({"keys":[root_key(&root, now + 86400000)]}),
    )]);
    let verifier = GoogleCallbackVerifier::new("3388")
        .with_http(reqwest::Client::new(), base)
        .with_root_keys(vec![root_key(&root, now - 1)])
        .unwrap();
    assert!(verifier.verify(&envelope).await.is_ok());
    handle.join().unwrap();
    assert_eq!(requests.lock().unwrap().len(), 1);

    let verifier = GoogleCallbackVerifier::new("3388")
        .with_http(reqwest::Client::new(), "http://127.0.0.1:1")
        .with_root_keys(vec![root_key(&ec_key(), now + 86400000)])
        .unwrap();
    assert!(matches!(
        verifier.verify(&envelope).await,
        Err(Error::Callback("intermediate signing key signature failed"))
    ));
}

#[tokio::test]
async fn follows_class_pagination_without_losing_resources() {
    let (base, requests, handle) = server(vec![
        (
            200,
            json!({"resources":[{"id":"3388.a"}],"pagination":{"nextPageToken":"next"}}),
        ),
        (200, json!({"resources":[{"id":"3388.b"}]})),
    ]);
    let classes = client(&base)
        .list_classes("genericClass", "3388")
        .await
        .unwrap();
    handle.join().unwrap();
    assert_eq!(
        classes,
        vec![json!({"id":"3388.a"}), json!({"id":"3388.b"})]
    );
    assert_eq!(
        requests.lock().unwrap()[1].first_line,
        "GET /genericClass?issuerId=3388&token=next HTTP/1.1"
    );
}

#[test]
fn accepts_pem_trust_roots_and_ignores_unknown_verified_events() {
    let root = ec_key();
    let intermediate = ec_key();
    let envelope = callback(
        &root,
        &intermediate,
        "3388",
        &json!({"eventType":"future-event"}),
        2000,
    );
    let mut root = root_key(&root, 3000);
    let key = PKey::public_key_from_der(&STANDARD.decode(&root.key_value).unwrap()).unwrap();
    root.key_value = String::from_utf8(key.public_key_to_pem().unwrap()).unwrap();
    let verified = verify_callback_with_keys(
        &serde_json::to_vec(&envelope).unwrap(),
        "3388",
        &[root],
        1000,
    )
    .unwrap();
    assert_eq!((verified.object_id(), verified.event()), (None, None));
}

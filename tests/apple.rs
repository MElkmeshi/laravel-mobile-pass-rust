//! Public API and cryptographic interoperability coverage for Apple Wallet passes.

use std::{
    collections::BTreeMap,
    io::{Cursor, Write},
    sync::OnceLock,
};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, FixedOffset};
use openssl::{
    asn1::Asn1Time,
    bn::BigNum,
    hash::MessageDigest,
    pkcs7::{Pkcs7, Pkcs7Flags},
    pkcs12::Pkcs12,
    pkey::{PKey, Private},
    rsa::Rsa,
    stack::Stack,
    x509::{
        X509, X509NameBuilder,
        extension::{BasicConstraints, KeyUsage},
        store::{X509Store, X509StoreBuilder},
    },
};
use serde_json::{Value, json};
use spatie_mobile_pass::apple::*;
use zip::{ZipWriter, write::SimpleFileOptions};

fn pass(builder: ApplePassBuilder) -> ApplePassBuilder {
    builder
        .organization_name("My organization")
        .pass_type_identifier("pass.com.example")
        .team_identifier("ABCD1234EF")
        .serial_number("123456")
        .description("Hello!")
}
fn date(value: &str) -> DateTime<FixedOffset> {
    DateTime::parse_from_rfc3339(value).unwrap()
}
fn png() -> Vec<u8> {
    STANDARD.decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jRZkAAAAASUVORK5CYII=").unwrap()
}
fn image() -> Image {
    Image::remote(
        "https://example.test/icon.png",
        Some("https://example.test/icon2.png".into()),
        Some("https://example.test/icon3.png".into()),
    )
}
fn resolve(_: &str, _: bool) -> Result<Vec<u8>> {
    Ok(png())
}
fn archivable() -> ApplePassBuilder {
    pass(ApplePassBuilder::event_ticket()).image(ImageType::Icon, image())
}

struct Certificates {
    der: Vec<u8>,
    root: X509,
    intermediate: X509,
}
fn certificate(
    common: &str,
    key: &PKey<Private>,
    issuer: Option<(&X509, &PKey<Private>)>,
    ca: bool,
    serial: u32,
) -> X509 {
    let mut name = X509NameBuilder::new().unwrap();
    name.append_entry_by_text("CN", common).unwrap();
    let name = name.build();
    let mut cert = X509::builder().unwrap();
    cert.set_version(2).unwrap();
    cert.set_serial_number(&BigNum::from_u32(serial).unwrap().to_asn1_integer().unwrap())
        .unwrap();
    cert.set_subject_name(&name).unwrap();
    cert.set_issuer_name(issuer.map(|(cert, _)| cert.subject_name()).unwrap_or(&name))
        .unwrap();
    cert.set_pubkey(key).unwrap();
    cert.set_not_before(&Asn1Time::days_from_now(0).unwrap())
        .unwrap();
    cert.set_not_after(&Asn1Time::days_from_now(365).unwrap())
        .unwrap();
    let mut constraints = BasicConstraints::new();
    constraints.critical();
    if ca {
        constraints.ca();
    }
    cert.append_extension(constraints.build().unwrap()).unwrap();
    let mut usage = KeyUsage::new();
    usage.digital_signature();
    if ca {
        usage.key_cert_sign().crl_sign();
    }
    cert.append_extension(usage.build().unwrap()).unwrap();
    cert.sign(
        issuer.map(|(_, key)| key).unwrap_or(key),
        MessageDigest::sha256(),
    )
    .unwrap();
    cert.build()
}
fn certificates() -> &'static Certificates {
    static CERTIFICATES: OnceLock<Certificates> = OnceLock::new();
    CERTIFICATES.get_or_init(|| {
        let root_key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let root = certificate("Test root", &root_key, None, true, 1);
        let intermediate_key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let intermediate = certificate(
            "Test WWDR",
            &intermediate_key,
            Some((&root, &root_key)),
            true,
            2,
        );
        let leaf_key = PKey::from_rsa(Rsa::generate(2048).unwrap()).unwrap();
        let leaf = certificate(
            "pass.com.example",
            &leaf_key,
            Some((&intermediate, &intermediate_key)),
            false,
            3,
        );
        let mut chain = Stack::new().unwrap();
        chain.push(intermediate.clone()).unwrap();
        let der = Pkcs12::builder()
            .name("Test pass")
            .pkey(&leaf_key)
            .cert(&leaf)
            .ca(chain)
            .build2("test-password")
            .unwrap()
            .to_der()
            .unwrap();
        Certificates {
            der,
            root,
            intermediate,
        }
    })
}
fn identity() -> SigningIdentity {
    SigningIdentity::from_pkcs12(&certificates().der, "test-password").unwrap()
}
fn trust() -> X509Store {
    let mut store = X509StoreBuilder::new().unwrap();
    store.add_cert(certificates().root.clone()).unwrap();
    store.build()
}
fn zip_files(files: impl IntoIterator<Item = (String, Vec<u8>)>) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(&content).unwrap();
    }
    zip.finish().unwrap().into_inner()
}
fn repack(reader: &PkPassReader, name: &str, replacement: Option<Vec<u8>>) -> Vec<u8> {
    let mut files: BTreeMap<_, _> = reader
        .containing_files()
        .iter()
        .map(|name| (name.clone(), reader.file_content(name).unwrap().to_vec()))
        .collect();
    match replacement {
        Some(bytes) => {
            files.insert(name.into(), bytes);
        }
        None => {
            files.remove(name);
        }
    }
    zip_files(files)
}

#[test]
fn all_pass_styles_and_transport_variants_have_php_names() {
    for (builder, name, kind) in [
        (ApplePassBuilder::generic(), "generic", PassType::Generic),
        (ApplePassBuilder::coupon(), "coupon", PassType::Coupon),
        (
            ApplePassBuilder::event_ticket(),
            "event_ticket",
            PassType::EventTicket,
        ),
        (
            ApplePassBuilder::store_card(),
            "store_card",
            PassType::StoreCard,
        ),
        (
            ApplePassBuilder::airline(),
            "airline",
            PassType::BoardingPass,
        ),
        (ApplePassBuilder::train(), "train", PassType::BoardingPass),
        (
            ApplePassBuilder::boarding_pass(TransitType::Boat),
            "boarding",
            PassType::BoardingPass,
        ),
    ] {
        let builder = pass(builder).add_field(FieldType::Back, "terms", "No refunds");
        assert_eq!(builder.name(), name);
        assert_eq!(builder.pass_type(), kind);
        assert_eq!(
            builder.data().unwrap()[kind.as_str()]["backFields"][0]["value"],
            "No refunds"
        );
    }
}

#[test]
fn event_ticket_matches_pinned_php_snapshot() {
    let builder = pass(ApplePassBuilder::event_ticket())
        .add_field(FieldType::Header, "event", "Laracon EU")
        .add_field(FieldType::Primary, "venue", "Amsterdam")
        .add_field(FieldType::Secondary, "name", "Dan Johnson")
        .add_field(FieldType::Auxiliary, "seat", "A12");
    let expected: Value =
        serde_json::from_str(include_str!("fixtures/apple/event-ticket.json")).unwrap();
    assert_eq!(builder.data().unwrap(), expected);
}

#[test]
fn train_matches_pinned_php_snapshot() {
    let builder = pass(ApplePassBuilder::train())
        .organization_name("SNCB")
        .description("Brussels to Antwerp, coach 3")
        .field(
            FieldType::Header,
            FieldContent::new("departure")
                .value("BRU")
                .label("Brussels-Central"),
        )
        .field(
            FieldType::Header,
            FieldContent::new("destination")
                .value("ANT")
                .label("Antwerp-Central"),
        )
        .add_field(FieldType::Secondary, "name", "George Harrison")
        .passenger_name(PersonName {
            family_name: Some("Harrison".into()),
            given_name: Some("George".into()),
            ..Default::default()
        })
        .car_number("3")
        .departure_platform("A")
        .departure_station_name("Brussels-Central")
        .destination_platform("2")
        .destination_station_name("Antwerp-Central")
        .seats([Seat {
            number: Some("24B".into()),
            ..Default::default()
        }]);
    let expected: Value = serde_json::from_str(include_str!("fixtures/apple/train.json")).unwrap();
    assert_eq!(builder.data().unwrap(), expected);
}

#[test]
fn airline_and_boarding_semantics_match_php_wire_keys() {
    let data = pass(ApplePassBuilder::airline())
        .airline_code("EY")
        .flight_code("EY066")
        .flight_number("66")
        .departure_airport_code("AUH")
        .departure_airport_name("Abu Dhabi Intl")
        .departure_gate("D68")
        .departure_terminal("1")
        .destination_airport_code("LHR")
        .destination_airport_name("London Heathrow")
        .destination_gate("A10")
        .destination_terminal("5")
        .passenger_airline_ssrs(["WCHR".into()])
        .passenger_information_ssrs(["VGML".into()])
        .passenger_service_ssrs(["SPEQ".into()])
        .passenger_capabilities([
            PassengerCapability::PriorityBoarding,
            PassengerCapability::Carryon,
        ])
        .boarding_zone("A")
        .departure_city_name("Abu Dhabi")
        .destination_city_name("London")
        .membership_program_status("Gold")
        .ticket_fare_class("Economy")
        .international_documents_are_verified(false)
        .international_documents_verified_declaration_name("Travel Ready")
        .departure_location_security_programs([
            TransitSecurityProgram::TsaPreCheck,
            TransitSecurityProgram::GlobalEntry,
        ])
        .destination_location_security_programs([TransitSecurityProgram::Clear])
        .passenger_eligible_security_programs([TransitSecurityProgram::TsaPreCheck])
        .departure_location_time_zone("Asia/Dubai")
        .destination_location_time_zone("Europe/London")
        .lounge_place_ids(["lounge-1".into(), "lounge-2".into()])
        .data()
        .unwrap();
    assert_eq!(
        data["semantics"],
        json!({
            "airlineCode":"EY", "flightCode":"EY066", "flightNumber":"66", "departureAirportCode":"AUH", "departureAirportName":"Abu Dhabi Intl", "departureGate":"D68", "departureTerminal":"1", "destinationAirportCode":"LHR", "destinationAirportName":"London Heathrow", "destinationGate":"A10", "destinationTerminal":"5",
            "passengerAirlineSSRs":["WCHR"], "passengerInformationSSRs":["VGML"], "passengerServiceSSRs":["SPEQ"], "passengerCapabilities":["PKPassengerCapabilityPriorityBoarding","PKPassengerCapabilityCarryon"], "boardingZone":"A", "departureCityName":"Abu Dhabi", "destinationCityName":"London", "membershipProgramStatus":"Gold", "ticketFareClass":"Economy", "internationalDocumentsAreVerified":false, "internationalDocumentsVerifiedDeclarationName":"Travel Ready", "departureLocationSecurityPrograms":["PKTransitSecurityProgramTSAPreCheck","PKTransitSecurityProgramGlobalEntry"], "destinationLocationSecurityPrograms":["PKTransitSecurityProgramCLEAR"], "passengerEligibleSecurityPrograms":["PKTransitSecurityProgramTSAPreCheck"], "departureLocationTimeZone":"Asia/Dubai", "destinationLocationTimeZone":"Europe/London", "loungePlaceIDs":["lounge-1","lounge-2"]
        })
    );
    assert_eq!(
        ApplePassBuilder::from_content(data.clone())
            .unwrap()
            .data()
            .unwrap(),
        data
    );
}

#[test]
fn field_formatting_preserves_false_zero_and_php_placeholder_conversion() {
    let field = FieldContent::new("balance")
        .value("0")
        .label("")
        .attributed_value("<b>0</b>")
        .change_message("Now :value and :value")
        .currency_code("EUR")
        .number_style(NumberStyleType::Decimal)
        .date_style(DateType::Long)
        .time_style(TimeStyleType::Short)
        .relative(false)
        .ignores_timezone(false)
        .data_detector(DataDetectorType::Link)
        .text_alignment(TextAlignmentType::Right);
    assert_eq!(
        serde_json::to_value(field).unwrap(),
        json!({"key":"balance","value":"0","label":"","attributedValue":"<b>0</b>","changeMessage":"Now %@ and %@","currencyCode":"EUR","numberStyle":"PKNumberStyleDecimal","dateStyle":"PKDateStyleLong","timeStyle":"PKDateStyleShort","isRelative":false,"ignoresTimezone":false,"dataDetectorTypes":"PKDataDetectorTypeLink","textAlignment":"PKTextAlignmentRight"})
    );
}

#[test]
fn replacing_and_updating_fields_preserves_position_and_other_properties() {
    let data = pass(ApplePassBuilder::generic())
        .field(
            FieldType::Primary,
            FieldContent::new("seat")
                .value("A")
                .date_style(DateType::Long),
        )
        .add_field(FieldType::Primary, "other", "B")
        .field(
            FieldType::Primary,
            FieldContent::new("seat")
                .value("C")
                .date_style(DateType::Short),
        )
        .poster_field(
            PosterFieldType::Primary,
            FieldContent::new("seat").value("Z"),
        )
        .update_field("seat", "D", Some("Seat :value"), Some("New seat"))
        .data()
        .unwrap();
    assert_eq!(
        data["generic"]["primaryFields"],
        json!([
            {"key":"seat","value":"D","dateStyle":"PKDateStyleShort","changeMessage":"Seat %@","label":"New seat"},
            {"key":"other","value":"B","label":"Other"}
        ])
    );
    assert_eq!(data["posterGeneric"]["primaryFields"][0]["value"], "D");
}

#[test]
fn metadata_and_event_semantics_round_trip_with_falsy_values() {
    let when = date("2026-08-19T18:00:00+00:00");
    let builder = pass(ApplePassBuilder::event_ticket())
        .logo_text("Promotions")
        .app_launch_url("example://open")
        .grouping_identifier("event-1")
        .associated_store_identifiers([123, 456])
        .auxiliary_store_identifiers([789])
        .sharing_prohibited(false)
        .background_color(Color::from_hex("#642c00").unwrap())
        .foreground_color(Color(255, 255, 255))
        .label_color(Color(0, 0, 0))
        .footer_background_color(Color(100, 44, 0))
        .suppress_strip_shine(false)
        .suppress_header_darkening(false)
        .use_automatic_colors(false)
        .use_poster_layout()
        .event_name("Beatles Live at Shea")
        .event_type(EventType::LivePerformance)
        .event_start_date(when)
        .event_end_date(when)
        .event_start_date_info(EventDateInfo {
            ignore_time_components: Some(false),
            unannounced: Some(false),
            undetermined: Some(false),
            ..EventDateInfo::new(when)
        })
        .venue_location(Location {
            altitude: Some(10.0),
            relevant_text: Some("Dropped".into()),
            ..Location::new(52.3143, 4.9416)
        })
        .duration(0)
        .silence_requested(false)
        .tailgating_allowed(false)
        .artist_ids(["artist-1".into()])
        .album_ids(["album-1".into()])
        .playlist_ids(["playlist-1".into()]);
    let data = builder.data().unwrap();
    assert_eq!(data["backgroundColor"], "rgb(100, 44, 0)");
    assert_eq!(
        data["semantics"]["venueLocation"],
        json!({"latitude":52.3143,"longitude":4.9416})
    );
    assert_eq!(data["semantics"]["duration"], 0);
    assert_eq!(data["semantics"]["tailgatingAllowed"], false);
    assert_eq!(
        data["semantics"]["eventStartDateInfo"]["unannounced"],
        false
    );
    assert_eq!(
        ApplePassBuilder::hydrate(builder.state().unwrap())
            .unwrap()
            .data()
            .unwrap(),
        data
    );
}

#[test]
fn custom_user_info_merges_and_cannot_override_pass_type() {
    let data = pass(ApplePassBuilder::event_ticket())
        .user_info([
            ("12345".into(), json!("seat A")),
            ("passType".into(), json!("generic")),
        ])
        .user_info([("order".into(), json!({"id":42}))])
        .data()
        .unwrap();
    assert_eq!(
        data["userInfo"],
        json!({"12345":"seat A","passType":"eventTicket","order":{"id":42}})
    );
}

#[test]
fn vendor_extensions_survive_hydration_and_semantic_updates() {
    let data = pass(ApplePassBuilder::generic())
        .property("futureAppleKey", json!({"flag":false}))
        .semantic("vendor", json!([0, false]))
        .field(
            FieldType::Back,
            FieldContent::new("a")
                .value("value")
                .property("futureFieldKey", true),
        )
        .data()
        .unwrap();
    let hydrated = ApplePassBuilder::from_content(data.clone())
        .unwrap()
        .total_price(Price::new("0.00", "EUR"))
        .data()
        .unwrap();
    assert_eq!(hydrated["futureAppleKey"], data["futureAppleKey"]);
    assert_eq!(hydrated["generic"], data["generic"]);
    assert_eq!(hydrated["semantics"]["vendor"], json!([0, false]));
}

#[test]
fn barcode_arrays_keep_last_barcode_as_legacy_fallback() {
    let builder = pass(ApplePassBuilder::coupon())
        .barcode(Barcode::new(BarcodeType::Qr, "first").alt_text(""))
        .add_barcode(Barcode::new(BarcodeType::Pdf417, "last").encoding("utf-8"));
    let data = builder.data().unwrap();
    assert_eq!(data["barcodes"][0]["altText"], "");
    assert_eq!(
        data["barcode"],
        json!({"format":"PKBarcodeFormatPDF417","message":"last","messageEncoding":"utf-8"})
    );
    let replaced = builder
        .barcode(Barcode::new(BarcodeType::Aztec, "only"))
        .data()
        .unwrap();
    assert_eq!(replaced["barcodes"].as_array().unwrap().len(), 1);
}

#[test]
fn legacy_single_barcode_hydrates_and_unrecognized_formats_fail() {
    let mut data = pass(ApplePassBuilder::generic()).data().unwrap();
    data["barcode"] =
        json!({"format":"PKBarcodeFormatCode128","message":"0","messageEncoding":"iso-8859-1"});
    let normalized = ApplePassBuilder::from_content(data.clone())
        .unwrap()
        .data()
        .unwrap();
    assert_eq!(normalized["barcodes"], json!([data["barcode"]]));
    data["barcode"]["format"] = json!("unknown");
    assert!(ApplePassBuilder::from_content(data).is_err());
}

#[test]
fn wifi_barcode_uses_php_escaping_and_default_alt_text() {
    assert_eq!(
        wifi_uri("a;b:c,d\"e\\f", Some("p;w"), true),
        "WIFI:S:a\\;b\\:c\\,d\\\"e\\\\f;T:WPA;P:p\\;w;H:true;;"
    );
    assert_eq!(
        wifi_uri("Open Network", Some(""), false),
        "WIFI:S:Open Network;T:nopass;;"
    );
    let data = pass(ApplePassBuilder::generic())
        .wifi_barcode("Open", None, false, None)
        .add_wifi_network(WifiNetwork::new("Open", ""))
        .data()
        .unwrap();
    assert_eq!(data["barcode"]["altText"], "Open");
    assert_eq!(
        data["semantics"]["wifiAccess"],
        json!([{"ssid":"Open","password":""}])
    );
}

#[test]
fn relevance_supports_legacy_and_modern_keys_and_derives_first_interval_start() {
    let start = date("1965-08-15T18:00:00-04:00");
    let end = date("1965-08-15T23:00:00-04:00");
    let data = pass(ApplePassBuilder::event_ticket())
        .add_relevant_date(RelevantDate::for_interval(start, end))
        .add_relevant_date(RelevantDate::for_date(end))
        .max_distance(0)
        .add_location(Location::new(0.0, 0.0))
        .add_beacon(Beacon {
            major: Some(0),
            minor: Some(0),
            ..Beacon::new("f7826da6-4fa2-4e98-8024-bc5b71e0893e")
        })
        .data()
        .unwrap();
    assert_eq!(data["relevantDate"], "1965-08-15T18:00:00-04:00");
    assert_eq!(
        data["relevantDates"][1],
        json!({"date":"1965-08-15T23:00:00-04:00","relevantDate":"1965-08-15T23:00:00-04:00"})
    );
    assert_eq!(data["beacons"][0]["major"], 0);
    let explicit = ApplePassBuilder::from_content(data)
        .unwrap()
        .relevant_date(end)
        .data()
        .unwrap();
    assert_eq!(explicit["relevantDate"], "1965-08-15T23:00:00-04:00");
}

#[test]
fn relevance_hydrates_legacy_moments_and_rejects_incomplete_intervals() {
    let value =
        RelevantDate::from_content(json!({"relevantDate":"1965-08-15T20:00:00-04:00"})).unwrap();
    assert_eq!(
        value.to_content(),
        json!({"relevantDate":"1965-08-15T20:00:00-04:00","date":"1965-08-15T20:00:00-04:00"})
    );
    assert!(RelevantDate::from_content(json!({"startDate":"1965-08-15T20:00:00-04:00"})).is_err());
    assert!(RelevantDate::from_content(json!({})).is_err());
}

#[test]
fn seat_legacy_keys_prefer_wire_keys_and_keep_all_modern_properties() {
    let seat = Seat::from_content(json!({"number":"99","seatNumber":"22","row":"8","seatAisle":"A","seatLevel":"Lower","seatSectionColor":"rgb(1,2,3)"})).unwrap();
    assert_eq!(
        serde_json::to_value(seat).unwrap(),
        json!({"seatNumber":"22","seatRow":"8","seatAisle":"A","seatLevel":"Lower","seatSectionColor":"rgb(1,2,3)"})
    );
}

#[test]
fn personalization_requires_nfc_and_false_nfc_authentication_is_omitted() {
    let builder = pass(ApplePassBuilder::store_card()).personalization(Personalization::new(
        "Sign up",
        [PersonalizationField::Name],
    ));
    assert!(matches!(
        builder.data(),
        Err(Error::PersonalizationRequiresNfc)
    ));
    assert_eq!(
        builder
            .nfc(NfcPayload::new("reward", "key"))
            .data()
            .unwrap()["nfc"],
        json!({"message":"reward","encryptionPublicKey":"key"})
    );
}

#[test]
fn validation_rejects_missing_required_metadata_and_invalid_field_collections() {
    assert!(matches!(
        ApplePassBuilder::generic().data(),
        Err(Error::InvalidPass(_))
    ));
    for (key, value) in [
        ("description", json!("")),
        ("teamIdentifier", json!(4)),
        ("formatVersion", json!(2)),
        ("sharingProhibited", json!("yes")),
        ("associatedStoreIdentifiers", json!(false)),
        ("generic", json!({"backFields":"bad"})),
    ] {
        assert!(
            pass(ApplePassBuilder::generic())
                .property(key, value)
                .data()
                .is_err(),
            "{key}"
        );
    }
    assert!(
        pass(ApplePassBuilder::new(PassType::BoardingPass))
            .data()
            .is_err()
    );
}

#[test]
fn web_service_credentials_are_paired_and_https_with_minimum_token_length() {
    let data = pass(ApplePassBuilder::generic())
        .web_service("https://example.test/prefix/", "1234567890123456")
        .unwrap()
        .data()
        .unwrap();
    assert_eq!(data["webServiceURL"], "https://example.test/prefix/passkit");
    assert!(
        pass(ApplePassBuilder::generic())
            .web_service("http://example.test", "1234567890123456")
            .is_err()
    );
    assert!(
        pass(ApplePassBuilder::generic())
            .web_service("https://example.test", "short")
            .is_err()
    );
    assert!(
        pass(ApplePassBuilder::generic())
            .property("authenticationToken", "1234567890123456")
            .data()
            .is_err()
    );
}

#[test]
fn generated_uuid_is_stable_and_omitted_options_stay_absent() {
    let builder = ApplePassBuilder::generic()
        .organization_name("Org")
        .description("Description")
        .team_identifier("TEAM")
        .pass_type_identifier("pass.test");
    let data = builder.data().unwrap();
    assert!(uuid::Uuid::parse_str(data["serialNumber"].as_str().unwrap()).is_ok());
    assert_eq!(builder.data().unwrap(), data);
    for key in [
        "barcodes",
        "barcode",
        "semantics",
        "nfc",
        "posterGeneric",
        "userInfo",
        "relevantDates",
        "sharingProhibited",
    ] {
        assert!(data.get(key).is_none(), "{key}");
    }
}

#[test]
fn color_parsing_checks_bounds_and_has_php_rgb_format() {
    assert_eq!(
        Color::from_hex("#642c00").unwrap().to_string(),
        "rgb(100, 44, 0)"
    );
    assert_eq!(
        Color::from_rgb_string("rgb(100,44,0)").unwrap(),
        Color(100, 44, 0)
    );
    for value in ["#xyzxyz", "#fff", "é12345"] {
        assert!(Color::from_hex(value).is_err());
    }
    assert!(Color::from_rgb_string("rgb(256,0,0)").is_err());
}

#[test]
fn state_supports_php_null_locales_and_retains_images_and_personalization() {
    let builder = archivable()
        .download_name("ticket.pkpass")
        .locale_strings("en", [("A", "B")])
        .personalization(Personalization::new("Join", [PersonalizationField::Name]))
        .nfc(NfcPayload::new("msg", "key"));
    let state = builder.state().unwrap();
    let restored: ApplePassState =
        serde_json::from_value(serde_json::to_value(&state).unwrap()).unwrap();
    assert_eq!(
        ApplePassBuilder::hydrate(restored)
            .unwrap()
            .state()
            .unwrap(),
        state
    );
    let state: ApplePassState = serde_json::from_value(
        json!({"content":pass(ApplePassBuilder::generic()).data().unwrap(),"locales":null}),
    )
    .unwrap();
    assert!(state.locales.is_empty());
}

#[test]
fn signed_archive_verifies_real_certificate_chain_and_every_asset_hash() {
    let bytes = archivable()
        .add_field(FieldType::Primary, "event", "Laracon")
        .generate_with(&identity(), &resolve)
        .unwrap();
    let reader = PkPassReader::from_bytes(&bytes).unwrap();
    reader.verify(&trust()).unwrap();
    assert_eq!(
        reader.pass_property("eventTicket.primaryFields.0.value"),
        Some(&json!("Laracon"))
    );
    assert_eq!(reader.file_content("icon.png"), Some(png().as_slice()));
    assert_eq!(
        reader
            .manifest_property("icon.png")
            .unwrap()
            .as_str()
            .unwrap()
            .len(),
        40
    );
    assert!(reader.file_content("missing").is_none());
    assert!(reader.pass_property("missing.key").is_none());
    assert_eq!(
        reader.builder().unwrap().data().unwrap(),
        *reader.pass_properties()
    );
}

#[test]
fn personalization_token_signatures_are_detached_binary_der_and_verify_verbatim() {
    let token = b"token\0\r\nwith\nbinary\xff";
    let identity = identity();
    let der = identity.sign(token).unwrap();
    let signature = Pkcs7::from_der(&der).unwrap();
    let certificates = Stack::new().unwrap();
    signature
        .verify(
            &certificates,
            &trust(),
            Some(token),
            None,
            Pkcs7Flags::BINARY,
        )
        .unwrap();
    assert!(
        signature
            .verify(
                &certificates,
                &trust(),
                Some(b"different token"),
                None,
                Pkcs7Flags::BINARY
            )
            .is_err()
    );
}

#[test]
fn signing_identity_rejects_invalid_pkcs12_password_and_supports_base64_and_extra_chain() {
    assert!(SigningIdentity::from_pkcs12(&certificates().der, "wrong").is_err());
    assert!(SigningIdentity::from_pkcs12(b"invalid", "password").is_err());
    assert!(SigningIdentity::from_base64("%%%", "password").is_err());
    let identity =
        SigningIdentity::from_base64(&STANDARD.encode(&certificates().der), "test-password")
            .unwrap()
            .with_chain_pem(&certificates().intermediate.to_pem().unwrap())
            .unwrap();
    assert!(identity.sign(b"token").is_ok());
}

#[test]
fn archive_rejects_tampered_assets_and_untrusted_signers() {
    let bytes = archivable().generate_with(&identity(), &resolve).unwrap();
    let reader = PkPassReader::from_bytes(&bytes).unwrap();
    assert!(
        reader
            .verify(&X509StoreBuilder::new().unwrap().build())
            .is_err()
    );
    let corrupted =
        PkPassReader::from_bytes(&repack(&reader, "icon.png", Some(b"changed".to_vec()))).unwrap();
    assert!(matches!(
        corrupted.verify_integrity(),
        Err(Error::InvalidArchive(_))
    ));
    corrupted.verify_signature(&trust()).unwrap();
}

#[test]
fn archive_detects_changed_manifest_even_when_hashes_are_self_consistent() {
    let reader =
        PkPassReader::from_bytes(&archivable().generate_with(&identity(), &resolve).unwrap())
            .unwrap();
    let mut manifest = reader.file_content("manifest.json").unwrap().to_vec();
    manifest.push(b'\n');
    let altered =
        PkPassReader::from_bytes(&repack(&reader, "manifest.json", Some(manifest))).unwrap();
    altered.verify_integrity().unwrap();
    assert!(altered.verify_signature(&trust()).is_err());
}

#[test]
fn archive_rejects_missing_or_unsigned_assets_and_missing_signatures() {
    let reader =
        PkPassReader::from_bytes(&archivable().generate_with(&identity(), &resolve).unwrap())
            .unwrap();
    let missing = PkPassReader::from_bytes(&repack(&reader, "icon.png", None)).unwrap();
    assert!(missing.verify_integrity().is_err());
    let extra = PkPassReader::from_bytes(&repack(&reader, "extra.png", Some(png()))).unwrap();
    assert!(extra.verify_integrity().is_err());
    let unsigned = PkPassReader::from_bytes(&repack(&reader, "signature", None)).unwrap();
    assert!(unsigned.verify_signature(&trust()).is_err());
}

#[test]
fn reader_rejects_invalid_archives_paths_json_and_decompression_limits() {
    assert!(PkPassReader::from_bytes(b"not zip").is_err());
    assert!(PkPassReader::from_bytes(&zip_files([("../escape".into(), vec![])])).is_err());
    assert!(
        PkPassReader::from_bytes(&zip_files([
            ("pass.json".into(), b"[]".to_vec()),
            ("manifest.json".into(), b"{}".to_vec())
        ]))
        .is_err()
    );
    let bytes = archivable().generate_with(&identity(), &resolve).unwrap();
    assert!(
        PkPassReader::with_limits(
            &bytes,
            ArchiveLimits {
                max_entries: 1,
                max_uncompressed_bytes: u64::MAX
            }
        )
        .is_err()
    );
    assert!(
        PkPassReader::with_limits(
            &bytes,
            ArchiveLimits {
                max_entries: 1024,
                max_uncompressed_bytes: 1
            }
        )
        .is_err()
    );
}

#[test]
fn all_image_variants_localization_and_personalization_are_signed_and_readable() {
    let builder = archivable()
        .locale_strings("en", [("QUOTE", "First")])
        .locale_strings("en", [("QUOTE", "A \"quote\"\nnext"), ("BACKSLASH", "\\")])
        .locale_strings("nl", [("HELLO", "Hallo")])
        .nfc(NfcPayload::new("reward", "public-key"))
        .personalization(Personalization::new(
            "Sign up",
            [
                PersonalizationField::Name,
                PersonalizationField::EmailAddress,
            ],
        ));
    let builder = [
        ImageType::Logo,
        ImageType::Strip,
        ImageType::Thumbnail,
        ImageType::Background,
        ImageType::Footer,
        ImageType::Artwork,
        ImageType::VenueMap,
        ImageType::PersonalizationLogo,
    ]
    .into_iter()
    .fold(builder, |builder, kind| {
        builder
            .image(kind, image())
            .locale_image("en", kind, image())
    });
    let bytes = builder.generate_with(&identity(), &resolve).unwrap();
    let reader = PkPassReader::from_bytes(&bytes).unwrap();
    reader.verify(&trust()).unwrap();
    for kind in [
        "icon",
        "logo",
        "strip",
        "thumbnail",
        "background",
        "footer",
        "artwork",
        "venueMap",
        "personalizationLogo",
    ] {
        for scale in ["", "@2x", "@3x"] {
            assert!(reader.contains_file(&format!("{kind}{scale}.png")));
        }
    }
    assert_eq!(
        reader.file_content("en.lproj/pass.strings"),
        Some(b"\"BACKSLASH\" = \"\\\\\";\n\"QUOTE\" = \"A \\\"quote\\\"\\nnext\";\n".as_slice())
    );
    assert!(reader.contains_file("en.lproj/venueMap@3x.png"));
    assert!(reader.contains_file("nl.lproj/pass.strings"));
    assert_eq!(
        serde_json::from_slice::<Value>(reader.file_content("personalization.json").unwrap())
            .unwrap()["description"],
        "Sign up"
    );
    let state = builder.state().unwrap();
    let hydrated = ApplePassBuilder::hydrate(state).unwrap();
    assert_eq!(
        hydrated.archive_files(&resolve).unwrap(),
        builder.archive_files(&resolve).unwrap()
    );
    let completed = PkPassReader::from_bytes(
        &hydrated
            .personalized(true)
            .generate_with(&identity(), &resolve)
            .unwrap(),
    )
    .unwrap();
    assert!(!completed.contains_file("personalization.json"));
    assert!(!completed.contains_file("personalizationLogo@2x.png"));
}

#[test]
fn remote_images_require_resolver_and_asset_paths_cannot_escape_archive() {
    assert!(matches!(
        archivable().generate(&identity()),
        Err(Error::RemoteImage(_))
    ));
    assert!(Image::new("/definitely-not-present.png", None, None).is_err());
    let unsafe_locale = archivable().locale_strings("../en", [("A", "B")]);
    assert!(matches!(
        unsafe_locale.archive_files(&resolve),
        Err(Error::InvalidAsset(_))
    ));
    assert!(
        pass(ApplePassBuilder::generic())
            .archive_files(&resolve)
            .is_err()
    );
}

#[test]
fn per_pass_authentication_matches_php_hmac_concatenated_literal_key() {
    let token = authentication_token("serial-123", "secret", "base64:app-key").unwrap();
    assert_eq!(
        token,
        "c8aeaaf84690990445641b28efb3afc00ffb4a66529bf0383547b4f0a9b2b734"
    );
    assert_ne!(
        token,
        authentication_token("serial-124", "secret", "base64:app-key").unwrap()
    );
    assert!(authentication_token("serial", "secret", "").is_err());
}

#[test]
fn raw_properties_allow_applying_defaults_before_validation() {
    let builder = ApplePassBuilder::generic();
    assert!(!builder.properties().contains_key("organizationName"));
    let serial = builder.properties()["serialNumber"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(builder.data().is_err());
    let configured = builder
        .organization_name("Default org")
        .pass_type_identifier("pass.example")
        .team_identifier("TEAM")
        .description("Description");
    assert_eq!(configured.data().unwrap()["serialNumber"], serial);
}

#[test]
fn reads_pinned_php_archive_and_normalizes_legacy_seat_keys() {
    let reader =
        PkPassReader::from_bytes(include_bytes!("fixtures/apple/php-reference.pkpass")).unwrap();
    reader.verify_integrity().unwrap();
    assert_eq!(
        reader.containing_files(),
        ["signature", "manifest.json", "pass.json", "icon.png"]
    );
    assert_eq!(
        reader.pass_property("semantics.seats.0.number"),
        Some(&json!("66F"))
    );
    assert_eq!(
        reader.manifest_property("pass.json"),
        Some(&json!("2b57d320d166cc8dbc18044414e9d2924d80f02a"))
    );
    assert_eq!(
        reader.builder().unwrap().data().unwrap()["semantics"]["seats"][0],
        json!({"seatNumber":"66F"})
    );
}

#[test]
fn every_pass_style_generates_and_verifies_using_local_images() {
    let fixture = std::path::Path::new(file!())
        .parent()
        .unwrap()
        .join("fixtures/apple/icon.png");
    let path = fixture.to_str().unwrap().to_owned();
    let image = Image::new(&path, Some(path.clone()), Some(path.clone())).unwrap();
    for builder in [
        ApplePassBuilder::generic(),
        ApplePassBuilder::coupon(),
        ApplePassBuilder::event_ticket(),
        ApplePassBuilder::store_card(),
        ApplePassBuilder::airline(),
        ApplePassBuilder::train(),
    ] {
        let builder = pass(builder).image(ImageType::Icon, image.clone());
        let reader = PkPassReader::from_bytes(&builder.generate(&identity()).unwrap()).unwrap();
        reader.verify(&trust()).unwrap();
        assert_eq!(
            reader.file_content("icon@3x.png"),
            Some(include_bytes!("fixtures/apple/icon.png").as_slice())
        );
        assert_eq!(reader.pass_properties(), &builder.data().unwrap());
    }
}

#[test]
fn reader_accepts_directory_entries_without_treating_them_as_unsigned_assets() {
    let original =
        PkPassReader::from_bytes(&archivable().generate_with(&identity(), &resolve).unwrap())
            .unwrap();
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_directory("en.lproj/", SimpleFileOptions::default())
        .unwrap();
    for name in original.containing_files() {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        zip.write_all(original.file_content(name).unwrap()).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    let reader = PkPassReader::from_bytes(&bytes).unwrap();
    reader.verify(&trust()).unwrap();
    assert!(reader.contains_file("en.lproj/"));
}

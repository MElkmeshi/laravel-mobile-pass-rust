use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{Error, GoogleWalletClient, Result};

/// Supported Google Wallet pass families.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassKind {
    /// A generic membership or other pass.
    Generic,
    /// A loyalty card.
    Loyalty,
    /// A coupon.
    Offer,
    /// An event ticket.
    EventTicket,
    /// An airline boarding pass.
    Boarding,
}

impl PassKind {
    /// Google REST class resource.
    pub const fn class_resource(self) -> &'static str {
        match self {
            Self::Generic => "genericClass",
            Self::Loyalty => "loyaltyClass",
            Self::Offer => "offerClass",
            Self::EventTicket => "eventTicketClass",
            Self::Boarding => "flightClass",
        }
    }

    /// Google REST object resource.
    pub const fn object_resource(self) -> &'static str {
        match self {
            Self::Generic => "genericObject",
            Self::Loyalty => "loyaltyObject",
            Self::Offer => "offerObject",
            Self::EventTicket => "eventTicketObject",
            Self::Boarding => "flightObject",
        }
    }

    /// PHP-compatible pass type used by the persistence integration.
    pub const fn pass_type(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Loyalty => "storeCard",
            Self::Offer => "coupon",
            Self::EventTicket => "eventTicket",
            Self::Boarding => "boardingPass",
        }
    }

    /// Resolve a persisted Google class resource.
    pub fn from_class_resource(resource: &str) -> Result<Self> {
        match resource {
            "genericClass" => Ok(Self::Generic),
            "loyaltyClass" => Ok(Self::Loyalty),
            "offerClass" => Ok(Self::Offer),
            "eventTicketClass" => Ok(Self::EventTicket),
            "flightClass" => Ok(Self::Boarding),
            _ => Err(Error::InvalidPass("googleClassType".into())),
        }
    }
}

/// One language/value pair in a Google localized string.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Translation {
    /// BCP 47 language code.
    pub language: String,
    /// Text in that language.
    pub value: String,
}

/// Default text and optional translated values in Google's native wire format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalizedString {
    /// Default text and language.
    pub default_value: Translation,
    /// Additional translations, in insertion order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub translated_values: Vec<Translation>,
}

impl LocalizedString {
    /// Create localized text in an explicit language.
    pub fn new(value: impl Into<String>, language: impl Into<String>) -> Self {
        Self {
            default_value: Translation {
                language: language.into(),
                value: value.into(),
            },
            translated_values: Vec::new(),
        }
    }

    /// Append a translation without replacing existing translations.
    pub fn add_translation(
        mut self,
        language: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        self.translated_values.push(Translation {
            language: language.into(),
            value: value.into(),
        });
        self
    }
}

impl From<&str> for LocalizedString {
    fn from(value: &str) -> Self {
        Self::new(value, "en-US")
    }
}

impl From<String> for LocalizedString {
    fn from(value: String) -> Self {
        Self::new(value, "en-US")
    }
}

/// A publicly hosted Google Wallet image.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    /// Public image source.
    pub source_uri: ImageSource,
}

/// URI of a publicly hosted image.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageSource {
    /// Public URI, not a local path.
    pub uri: String,
}

impl Image {
    /// Reference an already hosted image.
    pub fn from_url(url: impl Into<String>) -> Self {
        Self {
            source_uri: ImageSource { uri: url.into() },
        }
    }
}

/// A link module entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// Link destination.
    pub uri: String,
    /// Optional link label.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A text module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextModule {
    /// Heading.
    pub header: String,
    /// Body text.
    pub body: String,
    /// Stable module identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// An image module.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageModule {
    /// Hosted image.
    pub main_image: Image,
    /// Stable module identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

/// Geographic coordinates associated with a class.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// Latitude in degrees.
    pub latitude: f64,
    /// Longitude in degrees.
    pub longitude: f64,
}

/// Barcode symbologies supported by the PHP package.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarcodeType {
    /// QR code.
    #[serde(rename = "QR_CODE")]
    Qr,
    /// PDF417.
    #[serde(rename = "PDF_417")]
    Pdf417,
    /// Aztec.
    #[serde(rename = "AZTEC")]
    Aztec,
    /// Code 128.
    #[serde(rename = "CODE_128")]
    Code128,
    /// Code 39.
    #[serde(rename = "CODE_39")]
    Code39,
    /// Codabar.
    #[serde(rename = "CODABAR")]
    Codabar,
    /// EAN-13.
    #[serde(rename = "EAN_13")]
    Ean13,
}

/// PHP-compatible content stored in a mobile pass record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GooglePassContent {
    /// Class REST resource, for example eventTicketClass.
    pub google_class_type: String,
    /// Full issuer-qualified object ID.
    pub google_object_id: String,
    /// Full issuer-qualified class ID.
    pub google_class_id: String,
    /// Original object body, used unchanged for updates.
    pub google_object_payload: Value,
}

impl GooglePassContent {
    /// Google object resource resolved from the persisted class type.
    pub fn object_resource(&self) -> Result<&'static str> {
        Ok(PassKind::from_class_resource(&self.google_class_type)?.object_resource())
    }

    /// Build the payload claim for an existing object save URL.
    pub fn save_url_payload(&self) -> Result<Value> {
        Ok(json!({format!("{}s", self.object_resource()? ): [{"id": self.google_object_id}]}))
    }
}

fn set_path(map: &mut Map<String, Value>, path: &[&str], value: Value) {
    if let Some((first, rest)) = path.split_first() {
        if rest.is_empty() {
            map.insert((*first).into(), value);
        } else {
            let child = map.entry((*first).to_string()).or_insert_with(|| json!({}));
            if !child.is_object() {
                *child = json!({});
            }
            if let Some(child) = child.as_object_mut() {
                set_path(child, rest, value);
            }
        }
    }
}

fn append(map: &mut Map<String, Value>, path: &[&str], value: Value) {
    if let Some((first, rest)) = path.split_first() {
        let entry = map.entry((*first).to_string()).or_insert(Value::Null);
        if rest.is_empty() {
            if let Some(list) = entry.as_array_mut() {
                list.push(value);
            } else {
                *entry = Value::Array(vec![value]);
            }
        } else {
            if !entry.is_object() {
                *entry = json!({});
            }
            if let Some(child) = entry.as_object_mut() {
                append(child, rest, value);
            }
        }
    }
}

macro_rules! string_setters {
    ($($name:ident => [$($path:literal),+]),* $(,)?) => {$(
        #[doc = concat!("Set `", $($path, ".",)+ "` in the Google payload.")]
        pub fn $name(mut self, value: impl Into<String>) -> Self {
            set_path(&mut self.fields, &[$($path),+], Value::String(value.into()));
            self
        }
    )*};
}

macro_rules! localized_setters {
    ($($name:ident => [$($path:literal),+]),* $(,)?) => {$(
        #[doc = concat!("Set localized `", $($path, ".",)+ "` text.")]
        pub fn $name(mut self, value: impl Into<LocalizedString>) -> Self {
            set_path(&mut self.fields, &[$($path),+], json!(value.into()));
            self
        }
    )*};
}

macro_rules! common_methods {
    () => {
        /// Set a raw Google field, preserving native Google JSON shapes.
        pub fn field(mut self, name: impl Into<String>, value: Value) -> Self {
            self.fields.insert(name.into(), value);
            self
        }
        /// Add a link module entry.
        pub fn add_link(mut self, uri: impl Into<String>, description: Option<&str>) -> Self {
            append(
                &mut self.fields,
                &["linksModuleData", "uris"],
                json!(Link {
                    uri: uri.into(),
                    description: description.map(str::to_string)
                }),
            );
            self
        }
        /// Add a text module.
        pub fn add_text_module(
            mut self,
            header: impl Into<String>,
            body: impl Into<String>,
            id: Option<&str>,
        ) -> Self {
            append(
                &mut self.fields,
                &["textModulesData"],
                json!(TextModule {
                    header: header.into(),
                    body: body.into(),
                    id: id.map(str::to_string)
                }),
            );
            self
        }
        /// Add an image module referencing a hosted image.
        pub fn add_image_module(mut self, url: impl Into<String>, id: Option<&str>) -> Self {
            append(
                &mut self.fields,
                &["imageModulesData"],
                json!(ImageModule {
                    main_image: Image::from_url(url),
                    id: id.map(str::to_string)
                }),
            );
            self
        }
        /// Set a hero image URL.
        pub fn set_hero_image_url(self, url: impl Into<String>) -> Self {
            self.field("heroImage", json!(Image::from_url(url)))
        }
        /// Inspect native Google fields, including hydrated modules and translations.
        pub fn fields(&self) -> &Map<String, Value> {
            &self.fields
        }
    };
}

/// Builder for any of the five Google object types.
#[derive(Clone, Debug)]
pub struct GooglePassBuilder {
    kind: PassKind,
    issuer_id: String,
    class_suffix: Option<String>,
    object_suffix: String,
    fields: Map<String, Value>,
}

impl GooglePassBuilder {
    /// Create an object builder with a stable generated UUID suffix.
    pub fn new(kind: PassKind, issuer_id: impl Into<String>) -> Self {
        Self {
            kind,
            issuer_id: issuer_id.into(),
            class_suffix: None,
            object_suffix: uuid::Uuid::new_v4().to_string(),
            fields: Map::from_iter([("state".into(), json!("ACTIVE"))]),
        }
    }

    /// Select the class suffix, without the issuer prefix.
    pub fn set_class(mut self, suffix: impl Into<String>) -> Self {
        self.class_suffix = Some(suffix.into());
        self
    }

    /// Use a deterministic object suffix instead of a generated UUID.
    pub fn set_object_suffix(mut self, suffix: impl Into<String>) -> Self {
        self.object_suffix = suffix.into();
        self
    }

    /// Stable full object identifier.
    pub fn object_id(&self) -> String {
        format!("{}.{}", self.issuer_id, self.object_suffix)
    }

    /// Full class identifier, requiring a selected class.
    pub fn class_id(&self) -> Result<String> {
        let suffix = self.class_suffix.as_ref().ok_or_else(|| {
            Error::InvalidPass("call set_class before compiling a Google pass".into())
        })?;
        if self.issuer_id.is_empty() || suffix.is_empty() {
            return Err(Error::InvalidPass("classId".into()));
        }
        Ok(format!("{}.{}", self.issuer_id, suffix))
    }

    common_methods!();
    string_setters! {
        set_state => ["state"], set_account_id => ["accountId"], set_account_name => ["accountName"],
        set_title => ["title"], set_redemption_code => ["redemptionCode"], set_attendee_name => ["ticketHolderName"],
        set_passenger_name => ["passengerName"], set_seat_number => ["boardingAndSeatingInfo", "seatNumber"],
        set_confirmation_code => ["reservationInfo", "confirmationCode"],
        set_balance_label => ["loyaltyPoints", "label"], set_balance_string => ["loyaltyPoints", "balance", "string"],
        set_secondary_balance_label => ["secondaryLoyaltyPoints", "label"],
        set_secondary_balance_string => ["secondaryLoyaltyPoints", "balance", "string"],
    }
    localized_setters! {
        set_header => ["header"], set_card_title => ["cardTitle"], set_subheader => ["subheader"],
        set_section => ["seatInfo", "section"], set_row => ["seatInfo", "row"], set_seat => ["seatInfo", "seat"],
    }

    /// Set the primary loyalty points balance in micros, retaining a string balance if set.
    pub fn set_balance_micros(mut self, value: i64) -> Self {
        set_path(
            &mut self.fields,
            &["loyaltyPoints", "balance", "micros"],
            json!(value),
        );
        self
    }

    /// Set the secondary loyalty points balance in micros.
    pub fn set_secondary_balance_micros(mut self, value: i64) -> Self {
        set_path(
            &mut self.fields,
            &["secondaryLoyaltyPoints", "balance", "micros"],
            json!(value),
        );
        self
    }

    /// Explicitly enable or disable generic pass expiry notifications.
    pub fn set_expiry_notification_enabled(mut self, enabled: bool) -> Self {
        set_path(
            &mut self.fields,
            &["notifications", "expiryNotification", "enableNotification"],
            json!(enabled),
        );
        self
    }

    /// Set a barcode using Google's symbology names.
    pub fn set_barcode(
        mut self,
        format: BarcodeType,
        value: impl Into<String>,
        alternate_text: Option<&str>,
    ) -> Self {
        let mut barcode = json!({"type": format, "value": value.into()});
        if let Some(text) = alternate_text {
            barcode["alternateText"] = json!(text);
        }
        self.fields.insert("barcode".into(), barcode);
        self
    }

    /// Set a Wi-Fi QR code, escaping reserved Wi-Fi URI characters.
    pub fn set_wifi_barcode(
        self,
        ssid: &str,
        password: Option<&str>,
        hidden: bool,
        alternate_text: Option<&str>,
    ) -> Self {
        fn escape(value: &str) -> String {
            let mut escaped = String::new();
            for ch in value.chars() {
                if "\\;,:\"".contains(ch) {
                    escaped.push('\\');
                }
                escaped.push(ch);
            }
            escaped
        }
        let password = password.filter(|value| !value.is_empty());
        let mut value = format!(
            "WIFI:S:{};T:{}",
            escape(ssid),
            if password.is_some() { "WPA" } else { "nopass" }
        );
        if let Some(password) = password {
            value.push_str(&format!(";P:{}", escape(password)));
        }
        if hidden {
            value.push_str(";H:true");
        }
        value.push_str(";;");
        self.set_barcode(BarcodeType::Qr, value, Some(alternate_text.unwrap_or(ssid)))
    }

    /// Compile and validate the object without network or persistence side effects.
    pub fn compile(&self) -> Result<GooglePassContent> {
        let mut payload = self.fields.clone();
        payload.insert("id".into(), json!(self.object_id()));
        payload.insert("classId".into(), json!(self.class_id()?));
        filter_empty(&mut payload);
        validate_payload(self.kind, false, &Value::Object(payload.clone()))?;
        Ok(GooglePassContent {
            google_class_type: self.kind.class_resource().into(),
            google_object_id: self.object_id(),
            google_class_id: self.class_id()?,
            google_object_payload: Value::Object(payload),
        })
    }

    /// Create or patch the object and return content ready for persistence.
    pub async fn save(&self, client: &GoogleWalletClient) -> Result<GooglePassContent> {
        let content = self.compile()?;
        client
            .insert_object(
                self.kind.object_resource(),
                &content.google_object_id,
                &content.google_object_payload,
            )
            .await?;
        Ok(content)
    }
}

/// Builder and hydrated representation of a Google class.
#[derive(Clone, Debug)]
pub struct GooglePassClass {
    kind: PassKind,
    id: String,
    fields: Map<String, Value>,
}

impl GooglePassClass {
    /// Create a class from an issuer ID and suffix.
    pub fn new(kind: PassKind, issuer_id: &str, suffix: &str) -> Self {
        Self {
            kind,
            id: format!("{issuer_id}.{suffix}"),
            fields: Map::new(),
        }
    }

    /// Hydrate a class without discarding modules, images or localized values.
    pub fn from_payload(kind: PassKind, payload: Value) -> Result<Self> {
        let mut fields = payload
            .as_object()
            .ok_or_else(|| Error::InvalidPass("class must be an object".into()))?
            .clone();
        let id = required_string(&payload, "id")?.to_string();
        let pairs: &[(&str, &str)] = match kind {
            PassKind::Generic => &[
                ("cardTitle", "cardTitle"),
                ("header", "header"),
                ("subheader", "subheader"),
            ],
            PassKind::Loyalty => &[
                ("localizedProgramName", "programName"),
                ("localizedRewardsTier", "rewardsTier"),
                ("localizedRewardsTierLabel", "rewardsTierLabel"),
                ("localizedAccountNameLabel", "accountNameLabel"),
                ("localizedAccountIdLabel", "accountIdLabel"),
            ],
            PassKind::Offer => &[
                ("localizedTitle", "title"),
                ("localizedProvider", "provider"),
                ("localizedDetails", "details"),
                ("localizedFinePrint", "finePrint"),
            ],
            PassKind::EventTicket => &[("eventName", "eventName")],
            PassKind::Boarding => &[],
        };
        for (localized, fallback) in pairs {
            hydrate_localized(&mut fields, localized, fallback);
        }
        if let Some(venue) = fields.get_mut("venue").and_then(Value::as_object_mut) {
            hydrate_localized(venue, "name", "name");
            hydrate_localized(venue, "address", "address");
        }
        Ok(Self { kind, id, fields })
    }

    /// Full issuer-qualified class identifier.
    pub fn id(&self) -> &str {
        &self.id
    }

    common_methods!();
    string_setters! {
        set_issuer_name => ["issuerName"], set_background_color => ["hexBackgroundColor"],
        set_redemption_channel => ["redemptionChannel"], set_airline_code => ["flightHeader", "carrier", "airlineCode"],
        set_flight_number => ["flightHeader", "flightNumber"], set_origin_airport_code => ["origin", "airportIataCode"],
        set_destination_airport_code => ["destination", "airportIataCode"],
    }
    localized_setters! {
        set_card_title => ["cardTitle"], set_header => ["header"], set_subheader => ["subheader"],
        set_event_name => ["eventName"], set_venue_name => ["venue", "name"], set_venue_address => ["venue", "address"],
    }

    fn paired_localized(mut self, plain: &str, localized: &str, value: LocalizedString) -> Self {
        self.fields
            .insert(plain.into(), json!(value.default_value.value));
        self.fields.insert(localized.into(), json!(value));
        self
    }

    /// Set the loyalty program name and its localized counterpart.
    pub fn set_program_name(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("programName", "localizedProgramName", value.into())
    }
    /// Set offer title and its localized counterpart.
    pub fn set_title(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("title", "localizedTitle", value.into())
    }
    /// Set loyalty rewards tier and translations.
    pub fn set_rewards_tier(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("rewardsTier", "localizedRewardsTier", value.into())
    }
    /// Set loyalty tier label and translations.
    pub fn set_rewards_tier_label(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized(
            "rewardsTierLabel",
            "localizedRewardsTierLabel",
            value.into(),
        )
    }
    /// Set account name label and translations.
    pub fn set_account_name_label(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized(
            "accountNameLabel",
            "localizedAccountNameLabel",
            value.into(),
        )
    }
    /// Set account ID label and translations.
    pub fn set_account_id_label(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("accountIdLabel", "localizedAccountIdLabel", value.into())
    }
    /// Set offer provider and translations.
    pub fn set_provider(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("provider", "localizedProvider", value.into())
    }
    /// Set offer details and translations.
    pub fn set_details(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("details", "localizedDetails", value.into())
    }
    /// Set offer fine print and translations.
    pub fn set_fine_print(self, value: impl Into<LocalizedString>) -> Self {
        self.paired_localized("finePrint", "localizedFinePrint", value.into())
    }

    /// Set the class logo URL.
    pub fn set_logo_url(self, url: impl Into<String>) -> Self {
        self.field("logo", json!(Image::from_url(url)))
    }
    /// Set the loyalty program logo URL.
    pub fn set_program_logo_url(self, url: impl Into<String>) -> Self {
        self.field("programLogo", json!(Image::from_url(url)))
    }
    /// Set an event's start timestamp.
    pub fn set_start_date(mut self, date: chrono::DateTime<chrono::FixedOffset>) -> Self {
        set_path(
            &mut self.fields,
            &["dateTime", "start"],
            json!(date.to_rfc3339()),
        );
        self
    }
    /// Set a flight's scheduled local departure timestamp.
    pub fn set_local_scheduled_departure_date_time(
        self,
        date: chrono::DateTime<chrono::FixedOffset>,
    ) -> Self {
        self.field("localScheduledDepartureDateTime", json!(date.to_rfc3339()))
    }
    /// Append a geographic location.
    pub fn add_location(mut self, latitude: f64, longitude: f64) -> Self {
        append(
            &mut self.fields,
            &["locations"],
            json!(Location {
                latitude,
                longitude
            }),
        );
        self
    }

    /// Compile a class, always resetting review status for approved class updates.
    pub fn compile(&self) -> Result<Value> {
        let mut fields = self.fields.clone();
        fields.insert("id".into(), json!(self.id));
        fields.insert("reviewStatus".into(), json!("UNDER_REVIEW"));
        filter_empty(&mut fields);
        let payload = Value::Object(fields);
        validate_payload(self.kind, true, &payload)?;
        Ok(payload)
    }

    /// Insert a class, patching it if it already exists.
    pub async fn save(&self, client: &GoogleWalletClient) -> Result<Value> {
        client
            .insert_class(self.kind.class_resource(), &self.id, &self.compile()?)
            .await
    }
    /// Retire a class without invalidating existing passes.
    pub async fn retire(&self, client: &GoogleWalletClient) -> Result<Value> {
        client
            .patch_class(
                self.kind.class_resource(),
                &self.id,
                &json!({"reviewStatus": "REJECTED"}),
            )
            .await
    }
    /// Find a class by suffix, returning None only on HTTP 404.
    pub async fn find(
        client: &GoogleWalletClient,
        kind: PassKind,
        issuer_id: &str,
        suffix: &str,
    ) -> Result<Option<Self>> {
        match client
            .get_class(kind.class_resource(), &format!("{issuer_id}.{suffix}"))
            .await
        {
            Ok(payload) => Self::from_payload(kind, payload).map(Some),
            Err(Error::Request { status: 404, .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }
    /// List and hydrate an issuer's classes.
    pub async fn all(
        client: &GoogleWalletClient,
        kind: PassKind,
        issuer_id: &str,
    ) -> Result<Vec<Self>> {
        client
            .list_classes(kind.class_resource(), issuer_id)
            .await?
            .into_iter()
            .map(|payload| Self::from_payload(kind, payload))
            .collect()
    }
}

fn filter_empty(fields: &mut Map<String, Value>) {
    fields.retain(|_, value| {
        !value.is_null()
            && !matches!(value, Value::Array(values) if values.is_empty())
            && !matches!(value, Value::Object(values) if values.is_empty())
    });
}

fn required_string<'a>(payload: &'a Value, key: &str) -> Result<&'a str> {
    payload
        .pointer(&format!("/{}", key.replace('.', "/")))
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| Error::InvalidPass(key.into()))
}

fn hydrate_localized(fields: &mut Map<String, Value>, key: &str, fallback: &str) {
    if let Some(text) = fields
        .get(key)
        .and_then(|value| value.pointer("/defaultValue/value"))
        .and_then(Value::as_str)
        .map(str::to_string)
    {
        if key != fallback {
            fields.insert(fallback.into(), json!(text));
        }
        if let Some(default) = fields
            .get_mut(key)
            .and_then(|value| value.get_mut("defaultValue"))
            .and_then(Value::as_object_mut)
        {
            default
                .entry("language".to_string())
                .or_insert_with(|| json!("en-US"));
        }
        return;
    }
    if let Some(text) = fields.get(fallback).and_then(Value::as_str) {
        fields.insert(key.into(), json!(LocalizedString::from(text)));
    }
}

fn optional_path(value: &Value, path: &[&str], string: bool, field: &str) -> Result<()> {
    if value.is_null() {
        return Ok(());
    }
    let Some((first, rest)) = path.split_first() else {
        return if if string {
            value.is_string()
        } else {
            value.is_array() || value.is_object()
        } {
            Ok(())
        } else {
            Err(Error::InvalidPass(field.into()))
        };
    };
    if *first == "*" {
        if let Some(values) = value.as_array() {
            for value in values {
                optional_path(value, rest, string, field)?;
            }
        } else if let Some(values) = value.as_object() {
            for value in values.values() {
                optional_path(value, rest, string, field)?;
            }
        }
    } else if let Some(value) = value.get(*first) {
        optional_path(value, rest, string, field)?;
    }
    Ok(())
}

/// Validate required identifiers, class-specific fields and common module shapes.
/// Unknown fields are preserved so newer Google fields survive persistence.
pub fn validate_payload(kind: PassKind, class: bool, payload: &Value) -> Result<()> {
    let fields = payload
        .as_object()
        .ok_or_else(|| Error::InvalidPass("payload must be an object".into()))?;
    required_string(payload, "id")?;
    if class {
        match kind {
            PassKind::Loyalty => {
                required_string(payload, "programName")?;
            }
            PassKind::Offer => {
                required_string(payload, "title")?;
            }
            PassKind::EventTicket => {
                required_string(payload, "eventName.defaultValue.value")?;
                required_string(payload, "eventName.defaultValue.language")?;
            }
            _ => {}
        }
    } else {
        required_string(payload, "classId")?;
    }
    for (key, value) in fields {
        if value.is_null() {
            continue;
        }
        let array_field = matches!(
            key.as_str(),
            "barcode"
                | "heroImage"
                | "logo"
                | "programLogo"
                | "header"
                | "cardTitle"
                | "subheader"
                | "eventName"
                | "venue"
                | "dateTime"
                | "seatInfo"
                | "notifications"
                | "loyaltyPoints"
                | "secondaryLoyaltyPoints"
                | "boardingAndSeatingInfo"
                | "reservationInfo"
                | "flightHeader"
                | "origin"
                | "destination"
                | "linksModuleData"
                | "textModulesData"
                | "imageModulesData"
                | "locations"
        ) || key.starts_with("localized");
        if array_field && !(value.is_object() || value.is_array()) {
            return Err(Error::InvalidPass(key.clone()));
        }
        if matches!(
            key.as_str(),
            "id" | "classId"
                | "issuerName"
                | "state"
                | "reviewStatus"
                | "hexBackgroundColor"
                | "accountId"
                | "accountName"
                | "title"
                | "programName"
                | "rewardsTier"
                | "rewardsTierLabel"
                | "accountNameLabel"
                | "accountIdLabel"
                | "provider"
                | "details"
                | "finePrint"
                | "redemptionCode"
                | "redemptionChannel"
                | "ticketHolderName"
                | "passengerName"
                | "localScheduledDepartureDateTime"
        ) && !value.is_string()
        {
            return Err(Error::InvalidPass(key.clone()));
        }
    }
    for key in ["textModulesData", "imageModulesData", "locations"] {
        if let Some(value) = fields.get(key).filter(|value| !value.is_null()) {
            let entries = value
                .as_array()
                .ok_or_else(|| Error::InvalidPass(key.into()))?;
            for entry in entries {
                let entry = entry
                    .as_object()
                    .ok_or_else(|| Error::InvalidPass(key.into()))?;
                for (field, value) in entry {
                    if value.is_null() {
                        continue;
                    }
                    let valid = match (key, field.as_str()) {
                        ("locations", "latitude" | "longitude") => {
                            value.is_number()
                                || value
                                    .as_str()
                                    .is_some_and(|value| value.parse::<f64>().is_ok())
                        }
                        ("imageModulesData", "mainImage") => value.is_object() || value.is_array(),
                        (_, "id" | "header" | "body") => value.is_string(),
                        _ => true,
                    };
                    if !valid {
                        return Err(Error::InvalidPass(format!("{key}.{field}")));
                    }
                }
            }
        }
    }
    for (path, string) in [
        ("linksModuleData.uris", false),
        ("linksModuleData.uris.*.uri", true),
        ("linksModuleData.uris.*.description", true),
    ] {
        optional_path(payload, &path.split('.').collect::<Vec<_>>(), string, path)?;
    }
    if class {
        for (path, string) in [
            ("flightHeader.carrier", false),
            ("flightHeader.carrier.airlineCode", true),
            ("flightHeader.flightNumber", true),
            ("origin.airportIataCode", true),
            ("destination.airportIataCode", true),
            ("venue.name", false),
            ("venue.address", false),
        ] {
            optional_path(payload, &path.split('.').collect::<Vec<_>>(), string, path)?;
        }
        let localized = [
            "cardTitle",
            "subheader",
            "header",
            "eventName",
            "venue.name",
            "venue.address",
            "localizedProgramName",
            "localizedRewardsTier",
            "localizedRewardsTierLabel",
            "localizedAccountNameLabel",
            "localizedAccountIdLabel",
            "localizedTitle",
            "localizedProvider",
            "localizedDetails",
            "localizedFinePrint",
        ];
        for key in localized {
            for (suffix, string) in [
                ("defaultValue.value", true),
                ("defaultValue.language", true),
                ("translatedValues", false),
                ("translatedValues.*.language", true),
                ("translatedValues.*.value", true),
            ] {
                let path = format!("{key}.{suffix}");
                optional_path(payload, &path.split('.').collect::<Vec<_>>(), string, &path)?;
            }
        }
    }
    Ok(())
}

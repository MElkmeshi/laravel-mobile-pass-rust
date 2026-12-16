use std::{collections::BTreeMap, fmt, path::Path};

use chrono::{DateTime, FixedOffset, SecondsFormat};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{Error, Result};

macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $wire:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $(#[doc = $wire] #[serde(rename = $wire)] $variant),+
        }
        impl $name {
            /// Returns the Apple wire value.
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire),+ }
            }
        }
        impl From<$name> for Value {
            fn from(value: $name) -> Self { Self::String(value.as_str().into()) }
        }
    };
}

string_enum! { /// The five Apple pass styles.
    PassType { BoardingPass => "boardingPass", Coupon => "coupon", EventTicket => "eventTicket", StoreCard => "storeCard", Generic => "generic" }
}
string_enum! { /// Supported barcode formats, including the PHP package's extended formats.
    BarcodeType { Qr => "PKBarcodeFormatQR", Pdf417 => "PKBarcodeFormatPDF417", Aztec => "PKBarcodeFormatAztec", Code128 => "PKBarcodeFormatCode128", Code39 => "PKBarcodeFormatCode39", Codabar => "PKBarcodeFormatCodabar", Ean13 => "PKBarcodeFormatEAN13" }
}
string_enum! { /// A standard field collection.
    FieldType { Header => "headerFields", Primary => "primaryFields", Secondary => "secondaryFields", Auxiliary => "auxiliaryFields", Back => "backFields" }
}
string_enum! { /// A poster-generic field collection.
    PosterFieldType { Header => "headerFields", Primary => "primaryFields", Footer => "footerFields", Back => "backFields" }
}
string_enum! { /// Date formatting style.
    DateType { None => "PKDateStyleNone", Short => "PKDateStyleShort", Medium => "PKDateStyleMedium", Long => "PKDateStyleLong", Full => "PKDateStyleFull" }
}
/// Time formatting uses the same wire constants as date formatting.
pub type TimeStyleType = DateType;
string_enum! { /// Numeric formatting style.
    NumberStyleType { Decimal => "PKNumberStyleDecimal", Percent => "PKNumberStylePercent", Scientific => "PKNumberStyleScientific", SpellOut => "PKNumberStyleSpellOut" }
}
string_enum! { /// Automatic detection applied to field contents.
    DataDetectorType { PhoneNumber => "PKDataDetectorTypePhoneNumber", Link => "PKDataDetectorTypeLink", Address => "PKDataDetectorTypeAddress", CalendarEvent => "PKDataDetectorTypeCalendarEvent" }
}
string_enum! { /// Field text alignment.
    TextAlignmentType { Left => "PKTextAlignmentLeft", Center => "PKTextAlignmentCenter", Right => "PKTextAlignmentRight", Natural => "PKTextAlignmentNatural" }
}
string_enum! { /// Boarding-pass transport mode.
    TransitType { Air => "PKTransitTypeAir", Boat => "PKTransitTypeBoat", Bus => "PKTransitTypeBus", Generic => "PKTransitTypeGeneric", Train => "PKTransitTypeTrain" }
}
string_enum! { /// Event semantics category.
    EventType { Generic => "PKEventTypeGeneric", LivePerformance => "PKEventTypeLivePerformance", Movie => "PKEventTypeMovie", Sports => "PKEventTypeSports", Conference => "PKEventTypeConference", Convention => "PKEventTypeConvention", Workshop => "PKEventTypeWorkshop", SocialGathering => "PKEventTypeSocialGathering" }
}
string_enum! { /// Passenger capability semantics.
    PassengerCapability { Preboarding => "PKPassengerCapabilityPreboarding", PriorityBoarding => "PKPassengerCapabilityPriorityBoarding", Carryon => "PKPassengerCapabilityCarryon", PersonalItem => "PKPassengerCapabilityPersonalItem", LapInfant => "PKPassengerCapabilityLapInfant" }
}
string_enum! { /// Transit security program semantics.
    TransitSecurityProgram { TsaPreCheck => "PKTransitSecurityProgramTSAPreCheck", TsaPreCheckTouchlessId => "PKTransitSecurityProgramTSAPreCheckTouchlessID", Oss => "PKTransitSecurityProgramOSS", Iti => "PKTransitSecurityProgramITI", Itd => "PKTransitSecurityProgramITD", GlobalEntry => "PKTransitSecurityProgramGlobalEntry", Clear => "PKTransitSecurityProgramCLEAR" }
}
string_enum! { /// Information requested during personalization.
    PersonalizationField { Name => "PKPassPersonalizationFieldName", PostalCode => "PKPassPersonalizationFieldPostalCode", EmailAddress => "PKPassPersonalizationFieldEmailAddress", PhoneNumber => "PKPassPersonalizationFieldPhoneNumber" }
}
string_enum! { /// Built-in pass image names.
    ImageType { Icon => "icon", Logo => "logo", Strip => "strip", Thumbnail => "thumbnail", Background => "background", Footer => "footer", Artwork => "artwork", VenueMap => "venueMap", PersonalizationLogo => "personalizationLogo" }
}

/// An RGB color rendered in Apple's CSS-style representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    /// Parses a six-digit hexadecimal color, with or without a leading hash.
    pub fn from_hex(hex: &str) -> Result<Self> {
        let hex = hex.strip_prefix('#').unwrap_or(hex);
        if hex.len() != 6 || !hex.is_ascii() {
            return Err(Error::InvalidPass(
                "color must contain six hex digits".into(),
            ));
        }
        let parse = |s| {
            u8::from_str_radix(s, 16).map_err(|_| Error::InvalidPass("invalid hex color".into()))
        };
        Ok(Self(
            parse(&hex[..2])?,
            parse(&hex[2..4])?,
            parse(&hex[4..])?,
        ))
    }

    /// Parses the `rgb(r, g, b)` representation used in stored pass content.
    pub fn from_rgb_string(rgb: &str) -> Result<Self> {
        let body = rgb
            .strip_prefix("rgb(")
            .and_then(|s| s.strip_suffix(')'))
            .ok_or_else(|| Error::InvalidPass("invalid RGB color".into()))?;
        let values: std::result::Result<Vec<u8>, _> =
            body.split(',').map(|s| s.trim().parse::<u8>()).collect();
        match values.ok().as_deref() {
            Some([r, g, b]) => Ok(Self(*r, *g, *b)),
            _ => Err(Error::InvalidPass("invalid RGB color".into())),
        }
    }
}
impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "rgb({}, {}, {})", self.0, self.1, self.2)
    }
}
impl From<Color> for Value {
    fn from(value: Color) -> Self {
        Self::String(value.to_string())
    }
}

/// A barcode with a default ISO-8859-1 message encoding.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Barcode {
    /// Barcode symbology.
    pub format: BarcodeType,
    /// Encoded content.
    pub message: String,
    /// IANA character-set name.
    pub message_encoding: String,
    /// Human-readable fallback text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
}
impl Barcode {
    /// Creates a barcode using the PHP-compatible default encoding.
    pub fn new(format: BarcodeType, message: impl Into<String>) -> Self {
        Self {
            format,
            message: message.into(),
            message_encoding: "iso-8859-1".into(),
            alt_text: None,
        }
    }
    /// Sets fallback text, retaining an explicitly empty string.
    pub fn alt_text(mut self, text: impl Into<String>) -> Self {
        self.alt_text = Some(text.into());
        self
    }
    /// Overrides the message encoding.
    pub fn encoding(mut self, encoding: impl Into<String>) -> Self {
        self.message_encoding = encoding.into();
        self
    }
}

/// Extensible field content. Optional formatting properties use Apple's exact wire names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldContent {
    /// Unique field key within its collection.
    pub key: String,
    /// Values and formatting, including future vendor properties.
    #[serde(flatten)]
    pub properties: BTreeMap<String, Value>,
}
impl FieldContent {
    /// Creates a field without an implicit label or value.
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            properties: BTreeMap::new(),
        }
    }
    /// Adds or replaces a vendor field property.
    pub fn property(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.properties.insert(key.into(), value.into());
        self
    }
    /// Sets the visible value, preserving numbers, booleans, and strings.
    pub fn value(self, value: impl Into<Value>) -> Self {
        self.property("value", value)
    }
    /// Sets the label.
    pub fn label(self, label: impl Into<String>) -> Self {
        self.property("label", label.into())
    }
    /// Sets an attributed HTML value.
    pub fn attributed_value(self, value: impl Into<String>) -> Self {
        self.property("attributedValue", value.into())
    }
    /// Replaces every `:value` placeholder with Apple's `%@` placeholder.
    pub fn change_message(self, message: &str) -> Self {
        self.property("changeMessage", message.replace(":value", "%@"))
    }
    /// Sets date formatting.
    pub fn date_style(self, style: DateType) -> Self {
        self.property("dateStyle", style)
    }
    /// Sets time formatting.
    pub fn time_style(self, style: TimeStyleType) -> Self {
        self.property("timeStyle", style)
    }
    /// Sets number formatting.
    pub fn number_style(self, style: NumberStyleType) -> Self {
        self.property("numberStyle", style)
    }
    /// Sets the currency code.
    pub fn currency_code(self, code: impl Into<String>) -> Self {
        self.property("currencyCode", code.into())
    }
    /// Sets data detection, using the PHP package's scalar wire format.
    pub fn data_detector(self, detector: DataDetectorType) -> Self {
        self.property("dataDetectorTypes", detector)
    }
    /// Sets text alignment.
    pub fn text_alignment(self, alignment: TextAlignmentType) -> Self {
        self.property("textAlignment", alignment)
    }
    /// Controls timezone conversion.
    pub fn ignores_timezone(self, ignore: bool) -> Self {
        self.property("ignoresTimezone", ignore)
    }
    /// Controls relative date rendering.
    pub fn relative(self, relative: bool) -> Self {
        self.property("isRelative", relative)
    }
}

macro_rules! optional_entity {
    ($(#[$meta:meta])* $name:ident { $($(#[$attr:meta])* $field:ident : $ty:ty),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
        #[serde(rename_all = "camelCase")]
        pub struct $name {
            $(#[doc = stringify!($field)] $(#[$attr])* #[serde(default, skip_serializing_if = "Option::is_none")] pub $field: Option<$ty>),*
        }
    };
}
optional_entity! { /// Structured passenger name.
    PersonName { family_name: String, given_name: String, middle_name: String, name_prefix: String, name_suffix: String, nickname: String, phonetic_representation: String }
}
optional_entity! { /// Seat semantics using Apple seat-prefixed wire keys.
    Seat {
        #[serde(rename = "seatDescription")] description: String,
        #[serde(rename = "seatIdentifier")] identifier: String,
        #[serde(rename = "seatNumber")] number: String,
        #[serde(rename = "seatRow")] row: String,
        #[serde(rename = "seatSection")] section: String,
        #[serde(rename = "seatType")] seat_type: String,
        #[serde(rename = "seatAisle")] aisle: String,
        #[serde(rename = "seatLevel")] level: String,
        #[serde(rename = "seatSectionColor")] section_color: String
    }
}
impl Seat {
    /// Reads current wire keys and legacy bare keys, preferring the wire keys.
    pub fn from_content(mut value: Value) -> Result<Self> {
        if let Some(object) = value.as_object_mut() {
            for (old, new) in [
                ("description", "seatDescription"),
                ("identifier", "seatIdentifier"),
                ("number", "seatNumber"),
                ("row", "seatRow"),
                ("section", "seatSection"),
                ("type", "seatType"),
            ] {
                if let Some(value) = object.remove(old) {
                    object.entry(new).or_insert(value);
                }
            }
        }
        Ok(serde_json::from_value(value)?)
    }
}
optional_entity! { /// Additional information about an event date.
    EventDateInfo { date: String, ignore_time_components: bool, time_zone: String, unannounced: bool, undetermined: bool }
}
impl EventDateInfo {
    /// Creates date information with an ISO-8601 date preserving the offset.
    pub fn new(date: DateTime<FixedOffset>) -> Self {
        Self {
            date: Some(iso(date)),
            ..Self::default()
        }
    }
}

/// Price semantics retain null values, matching the PHP value object.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Price {
    /// Decimal amount as a string.
    pub amount: Option<String>,
    /// ISO currency code.
    pub currency_code: Option<String>,
}
impl Price {
    /// Creates a price without converting decimal strings to floating point.
    pub fn new(amount: impl Into<String>, currency_code: impl Into<String>) -> Self {
        Self {
            amount: Some(amount.into()),
            currency_code: Some(currency_code.into()),
        }
    }
}

/// Wi-Fi credentials used in pass semantics.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WifiNetwork {
    /// Network name.
    pub ssid: String,
    /// Network password.
    pub password: String,
}
impl WifiNetwork {
    /// Creates network credentials.
    pub fn new(ssid: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            ssid: ssid.into(),
            password: password.into(),
        }
    }
}

/// Builds a QR Wi-Fi URI with PHP-compatible escaping and WPA/nopass selection.
pub fn wifi_uri(ssid: &str, password: Option<&str>, hidden: bool) -> String {
    fn escape(s: &str) -> String {
        let mut out = String::new();
        for c in s.chars() {
            if "\\;,:\"".contains(c) {
                out.push('\\');
            }
            out.push(c);
        }
        out
    }
    let password = password.filter(|p| !p.is_empty());
    let mut uri = format!(
        "WIFI:S:{};T:{};",
        escape(ssid),
        if password.is_some() { "WPA" } else { "nopass" }
    );
    if let Some(password) = password {
        uri.push_str(&format!("P:{};", escape(password)));
    }
    if hidden {
        uri.push_str("H:true;");
    }
    uri.push(';');
    uri
}

/// A geographic relevance location or transit semantic location.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    /// Latitude in degrees.
    pub latitude: f64,
    /// Longitude in degrees.
    pub longitude: f64,
    /// Optional altitude in meters.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub altitude: Option<f64>,
    /// Lock-screen relevance message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relevant_text: Option<String>,
}
impl Location {
    /// Creates a coordinate pair.
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            altitude: None,
            relevant_text: None,
        }
    }
}
/// An iBeacon relevance trigger.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Beacon {
    /// Beacon UUID.
    #[serde(rename = "proximityUUID")]
    pub proximity_uuid: String,
    /// Optional major value, including zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub major: Option<u16>,
    /// Optional minor value, including zero.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minor: Option<u16>,
    /// Optional relevance message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relevant_text: Option<String>,
}
impl Beacon {
    /// Creates a beacon without a major or minor constraint.
    pub fn new(uuid: impl Into<String>) -> Self {
        Self {
            proximity_uuid: uuid.into(),
            major: None,
            minor: None,
            relevant_text: None,
        }
    }
}

/// NFC payload. False authentication is omitted, matching PHP output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NfcPayload {
    /// NFC message.
    pub message: String,
    /// Base64-encoded public encryption key.
    pub encryption_public_key: String,
    /// Requires device authentication when true.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub requires_authentication: bool,
}
impl NfcPayload {
    /// Creates an NFC payload without requiring authentication.
    pub fn new(message: impl Into<String>, encryption_public_key: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            encryption_public_key: encryption_public_key.into(),
            requires_authentication: false,
        }
    }
}
/// The separate `personalization.json` configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Personalization {
    /// Explanation shown to the user.
    pub description: String,
    /// Requested personal information.
    pub required_personalization_fields: Vec<PersonalizationField>,
    /// Optional terms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terms_and_conditions: Option<String>,
}
impl Personalization {
    /// Creates personalization settings.
    pub fn new(
        description: impl Into<String>,
        fields: impl IntoIterator<Item = PersonalizationField>,
    ) -> Self {
        Self {
            description: description.into(),
            required_personalization_fields: fields.into_iter().collect(),
            terms_and_conditions: None,
        }
    }
}

/// A relevance moment or complete interval.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelevantDate {
    /// One moment, written using both the iOS 18 and iOS 26 keys.
    Date(DateTime<FixedOffset>),
    /// An interval with both endpoints.
    Interval {
        /// Start of the interval.
        start: DateTime<FixedOffset>,
        /// End of the interval.
        end: DateTime<FixedOffset>,
    },
}
impl RelevantDate {
    /// Creates a relevance moment.
    pub fn for_date(date: DateTime<FixedOffset>) -> Self {
        Self::Date(date)
    }
    /// Creates a complete relevance interval.
    pub fn for_interval(start: DateTime<FixedOffset>, end: DateTime<FixedOffset>) -> Self {
        Self::Interval { start, end }
    }
    /// Reads either generation of single-date keys or a complete interval.
    pub fn from_content(value: Value) -> Result<Self> {
        let parse = |key: &str| -> Result<DateTime<FixedOffset>> {
            let text = value
                .get(key)
                .and_then(Value::as_str)
                .ok_or_else(|| Error::InvalidPass(format!("relevant date requires {key}")))?;
            DateTime::parse_from_rfc3339(text).map_err(|e| Error::InvalidPass(e.to_string()))
        };
        if value.get("date").is_some_and(|v| !v.is_null()) {
            return Ok(Self::Date(parse("date")?));
        }
        if value.get("relevantDate").is_some_and(|v| !v.is_null()) {
            return Ok(Self::Date(parse("relevantDate")?));
        }
        Ok(Self::Interval {
            start: parse("startDate")?,
            end: parse("endDate")?,
        })
    }
    /// The first moment at which this entry is relevant.
    pub fn moment(&self) -> DateTime<FixedOffset> {
        match self {
            Self::Date(date) => *date,
            Self::Interval { start, .. } => *start,
        }
    }
    /// Apple-compatible content.
    pub fn to_content(&self) -> Value {
        match self {
            Self::Date(date) => json!({"date": iso(*date), "relevantDate": iso(*date)}),
            Self::Interval { start, end } => {
                json!({"startDate": iso(*start), "endDate": iso(*end)})
            }
        }
    }
}
impl Serialize for RelevantDate {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        self.to_content().serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for RelevantDate {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        Self::from_content(Value::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// A persistent PHP-compatible image reference with optional Retina variants.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Image {
    /// Local path or remote URL for 1x artwork.
    pub x1_path: String,
    /// Local path or remote URL for 2x artwork.
    pub x2_path: Option<String>,
    /// Local path or remote URL for 3x artwork.
    pub x3_path: Option<String>,
    /// Whether the paths are remote URLs.
    #[serde(default)]
    pub is_remote: bool,
}
impl Image {
    /// Checks that all supplied local image files exist.
    pub fn new(path: impl Into<String>, x2: Option<String>, x3: Option<String>) -> Result<Self> {
        let image = Self {
            x1_path: path.into(),
            x2_path: x2,
            x3_path: x3,
            is_remote: false,
        };
        for path in image.paths().into_iter().flatten() {
            if !Path::new(path).is_file() {
                return Err(Error::InvalidAsset(path.into()));
            }
        }
        Ok(image)
    }
    /// Stores remote references without performing network requests.
    pub fn remote(url: impl Into<String>, x2: Option<String>, x3: Option<String>) -> Self {
        Self {
            x1_path: url.into(),
            x2_path: x2,
            x3_path: x3,
            is_remote: true,
        }
    }
    pub(crate) fn paths(&self) -> [Option<&str>; 3] {
        [
            Some(self.x1_path.as_str()),
            self.x2_path.as_deref(),
            self.x3_path.as_deref(),
        ]
    }
}

/// Localized strings and image references, suitable for database JSON columns.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Locale {
    /// Translation keys and values.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub strings: BTreeMap<String, String>,
    /// Image names and variants.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, Image>,
}

pub(crate) fn iso(date: DateTime<FixedOffset>) -> String {
    date.to_rfc3339_opts(SecondsFormat::Secs, false)
}

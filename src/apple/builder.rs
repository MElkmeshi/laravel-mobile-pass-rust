use std::collections::BTreeMap;

use chrono::{DateTime, FixedOffset};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{entities::iso, *};

/// Persistent builder state. `content`, `images`, and `locales` map to PHP database columns.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApplePassState {
    /// Compiled Apple pass JSON.
    pub content: Value,
    /// Image references with PHP-compatible path keys.
    #[serde(default)]
    pub images: BTreeMap<String, Image>,
    /// Localized strings and images.
    #[serde(default, deserialize_with = "nullable_locales")]
    pub locales: BTreeMap<String, Locale>,
    /// Optional user-facing download filename.
    #[serde(default)]
    pub download_name: Option<String>,
    /// Personalization configuration stored separately from pass content.
    #[serde(default)]
    pub personalization: Option<Personalization>,
    /// Whether the personalization handshake has completed.
    #[serde(default)]
    pub personalized: bool,
}

fn nullable_locales<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<BTreeMap<String, Locale>, D::Error> {
    Ok(Option::<BTreeMap<String, Locale>>::deserialize(deserializer)?.unwrap_or_default())
}

/// Fluent builder for all five Apple styles, including airline and train variants.
///
/// Properties supplied through `property` and `semantic` retain vendor extensions on hydration.
/// `data` validates the PHP package's required metadata and boarding transit type.
#[derive(Clone, Debug)]
pub struct ApplePassBuilder {
    pass_type: PassType,
    content: Map<String, Value>,
    /// Persistent image references, separate from pass.json.
    pub images: BTreeMap<String, Image>,
    /// Persistent locale data, separate from pass.json.
    pub locales: BTreeMap<String, Locale>,
    /// Optional download filename.
    pub download_name: Option<String>,
    /// Optional personalization configuration.
    pub personalization: Option<Personalization>,
    /// Whether to omit pending-personalization files.
    pub personalized: bool,
}

macro_rules! string_properties {
    ($($method:ident => $wire:literal),* $(,)?) => { $(
        #[doc = concat!("Sets `", $wire, "`.")]
        pub fn $method(self, value: impl Into<String>) -> Self { self.property($wire, value.into()) }
    )* };
}
macro_rules! string_semantics {
    ($($method:ident => $wire:literal),* $(,)?) => { $(
        #[doc = concat!("Sets the `", $wire, "` semantic.")]
        pub fn $method(self, value: impl Into<String>) -> Self { self.semantic($wire, value.into()) }
    )* };
}
macro_rules! typed_semantics {
    ($($method:ident : $ty:ty => $wire:literal),* $(,)?) => { $(
        #[doc = concat!("Sets the `", $wire, "` semantic.")]
        pub fn $method(self, value: $ty) -> Self { self.semantic($wire, json!(value)) }
    )* };
}
macro_rules! date_semantics {
    ($($method:ident => $wire:literal),* $(,)?) => { $(
        #[doc = concat!("Sets the `", $wire, "` semantic with an ISO-8601 date.")]
        pub fn $method(self, value: DateTime<FixedOffset>) -> Self { self.semantic($wire, iso(value)) }
    )* };
}
macro_rules! list_semantics {
    ($($method:ident : $ty:ty => $wire:literal),* $(,)?) => { $(
        #[doc = concat!("Sets the `", $wire, "` semantic list.")]
        pub fn $method(self, values: impl IntoIterator<Item = $ty>) -> Self { self.semantic($wire, json!(values.into_iter().collect::<Vec<_>>())) }
    )* };
}

impl ApplePassBuilder {
    /// Starts a pass, generating its stable UUID serial number immediately.
    pub fn new(pass_type: PassType) -> Self {
        let mut content = Map::new();
        content.insert("formatVersion".into(), json!(1));
        content.insert(
            "serialNumber".into(),
            json!(uuid::Uuid::new_v4().to_string()),
        );
        content.insert(pass_type.as_str().into(), json!({}));
        Self {
            pass_type,
            content,
            images: BTreeMap::new(),
            locales: BTreeMap::new(),
            download_name: None,
            personalization: None,
            personalized: false,
        }
    }
    /// Starts a generic pass.
    pub fn generic() -> Self {
        Self::new(PassType::Generic)
    }
    /// Starts a coupon.
    pub fn coupon() -> Self {
        Self::new(PassType::Coupon)
    }
    /// Starts an event ticket.
    pub fn event_ticket() -> Self {
        Self::new(PassType::EventTicket)
    }
    /// Starts a store card.
    pub fn store_card() -> Self {
        Self::new(PassType::StoreCard)
    }
    /// Starts a boarding pass for any transport mode.
    pub fn boarding_pass(transit: TransitType) -> Self {
        Self::new(PassType::BoardingPass).transit_type(transit)
    }
    /// Starts an airline boarding pass.
    pub fn airline() -> Self {
        Self::boarding_pass(TransitType::Air)
    }
    /// Starts a train boarding pass.
    pub fn train() -> Self {
        Self::boarding_pass(TransitType::Train)
    }
    /// Returns the pass style.
    pub fn pass_type(&self) -> PassType {
        self.pass_type
    }
    /// Returns unvalidated raw pass properties, including the stable generated serial number.
    /// Validation and derived compatibility properties are applied by `data`.
    pub fn properties(&self) -> &Map<String, Value> {
        &self.content
    }
    /// Returns the PHP-compatible builder name.
    pub fn name(&self) -> &'static str {
        match self.pass_type {
            PassType::BoardingPass => match self
                .content
                .get("boardingPass")
                .and_then(|v| v.get("transitType"))
                .and_then(Value::as_str)
            {
                Some("PKTransitTypeAir") => "airline",
                Some("PKTransitTypeTrain") => "train",
                _ => "boarding",
            },
            PassType::Coupon => "coupon",
            PassType::EventTicket => "event_ticket",
            PassType::StoreCard => "store_card",
            PassType::Generic => "generic",
        }
    }
    /// Hydrates pass JSON, preserving unknown vendor properties and normalizing legacy values.
    pub fn from_content(content: Value) -> Result<Self> {
        let mut content = content
            .as_object()
            .cloned()
            .ok_or_else(|| Error::InvalidPass("content must be an object".into()))?;
        let types: Vec<_> = [
            PassType::BoardingPass,
            PassType::Coupon,
            PassType::EventTicket,
            PassType::StoreCard,
            PassType::Generic,
        ]
        .into_iter()
        .filter(|kind| content.contains_key(kind.as_str()))
        .collect();
        if types.len() != 1 {
            return Err(Error::InvalidPass(
                "content must contain exactly one pass style".into(),
            ));
        }
        let mut builder = Self::new(types[0]);
        if let Some(dates) = content.get_mut("relevantDates") {
            let parsed: Vec<RelevantDate> = serde_json::from_value(dates.clone())?;
            *dates = json!(parsed);
        }
        if let Some(seats) = content
            .get_mut("semantics")
            .and_then(|s| s.get_mut("seats"))
        {
            let values = seats
                .as_array()
                .ok_or_else(|| Error::InvalidPass("seats must be an array".into()))?;
            let parsed = values
                .iter()
                .cloned()
                .map(Seat::from_content)
                .collect::<Result<Vec<_>>>()?;
            *seats = json!(parsed);
        }
        if let Some(nfc) = content.get_mut("nfc")
            && !nfc.is_null()
        {
            *nfc = json!(serde_json::from_value::<NfcPayload>(nfc.clone())?);
        }
        if let Some(barcodes) = content
            .get("barcodes")
            .and_then(Value::as_array)
            .filter(|v| !v.is_empty())
        {
            serde_json::from_value::<Vec<Barcode>>(Value::Array(barcodes.clone()))?;
        } else if let Some(barcode) = content.get("barcode").filter(|v| !v.is_null()).cloned() {
            let barcode: Barcode = serde_json::from_value(barcode)?;
            content.insert("barcodes".into(), json!([barcode]));
        }
        builder.content.extend(content);
        Ok(builder)
    }
    /// Restores content and all non-content database state.
    pub fn hydrate(state: ApplePassState) -> Result<Self> {
        let mut builder = Self::from_content(state.content)?;
        builder.images = state.images;
        builder.locales = state.locales;
        builder.download_name = state.download_name;
        builder.personalization = state.personalization;
        builder.personalized = state.personalized;
        Ok(builder)
    }
    /// Exports validated content together with separately persisted images and locale state.
    pub fn state(&self) -> Result<ApplePassState> {
        Ok(ApplePassState {
            content: self.data()?,
            images: self.images.clone(),
            locales: self.locales.clone(),
            download_name: self.download_name.clone(),
            personalization: self.personalization.clone(),
            personalized: self.personalized,
        })
    }
    /// Adds or replaces any top-level vendor property. Validation happens in `data`.
    pub fn property(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        self.content.insert(key.into(), value.into());
        self
    }
    /// Adds or replaces a semantic property without discarding existing semantic extensions.
    pub fn semantic(mut self, key: impl Into<String>, value: impl Into<Value>) -> Self {
        object_entry(&mut self.content, "semantics").insert(key.into(), value.into());
        self
    }
    /// Sets the boarding transit type.
    pub fn transit_type(mut self, transit: TransitType) -> Self {
        object_entry(&mut self.content, "boardingPass")
            .insert("transitType".into(), transit.into());
        self
    }
    /// Sets the optional download filename.
    pub fn download_name(mut self, name: impl Into<String>) -> Self {
        self.download_name = Some(name.into());
        self
    }
    /// Sets an image reference for any built-in artwork slot.
    pub fn image(mut self, kind: ImageType, image: Image) -> Self {
        self.images.insert(kind.as_str().into(), image);
        self
    }
    /// Sets a localized image reference.
    pub fn locale_image(
        mut self,
        language: impl Into<String>,
        kind: ImageType,
        image: Image,
    ) -> Self {
        self.locales
            .entry(language.into())
            .or_default()
            .images
            .insert(kind.as_str().into(), image);
        self
    }
    /// Merges strings for a language, replacing repeated translation keys.
    pub fn locale_strings<K: Into<String>, V: Into<String>>(
        mut self,
        language: impl Into<String>,
        strings: impl IntoIterator<Item = (K, V)>,
    ) -> Self {
        self.locales
            .entry(language.into())
            .or_default()
            .strings
            .extend(strings.into_iter().map(|(k, v)| (k.into(), v.into())));
        self
    }
    /// Enables personalization, requiring an NFC payload when the pass is compiled.
    pub fn personalization(mut self, settings: Personalization) -> Self {
        self.personalization = Some(settings);
        self
    }
    /// Marks personalization complete without mutating the stored configuration.
    pub fn personalized(mut self, completed: bool) -> Self {
        self.personalized = completed;
        self
    }
    /// Merges custom user information and reserves `passType` for the actual pass style.
    pub fn user_info(mut self, values: impl IntoIterator<Item = (String, Value)>) -> Self {
        let info = object_entry(&mut self.content, "userInfo");
        info.extend(values);
        self
    }
    /// Adds a fully configured field, replacing the same key without changing its position.
    pub fn field(mut self, kind: FieldType, field: FieldContent) -> Self {
        store_field(
            object_entry(&mut self.content, self.pass_type.as_str()),
            kind.as_str(),
            field,
        );
        self
    }
    /// Adds a poster-generic field alongside the older generic layout.
    pub fn poster_field(mut self, kind: PosterFieldType, field: FieldContent) -> Self {
        store_field(
            object_entry(&mut self.content, "posterGeneric"),
            kind.as_str(),
            field,
        );
        self
    }
    /// Adds a field with PHP's headline-style default label.
    pub fn add_field(self, kind: FieldType, key: &str, value: impl Into<Value>) -> Self {
        self.field(
            kind,
            FieldContent::new(key).value(value).label(headline(key)),
        )
    }
    /// Updates every matching key in standard and poster field collections.
    pub fn update_field(
        mut self,
        key: &str,
        value: impl Into<Value>,
        change_message: Option<&str>,
        label: Option<&str>,
    ) -> Self {
        let value = value.into();
        for block in [self.pass_type.as_str(), "posterGeneric"] {
            if let Some(fields) = self.content.get_mut(block).and_then(Value::as_object_mut) {
                for collection in fields.values_mut().filter_map(Value::as_array_mut) {
                    for field in collection
                        .iter_mut()
                        .filter(|v| v.get("key").and_then(Value::as_str) == Some(key))
                    {
                        if let Some(field) = field.as_object_mut() {
                            field.insert("value".into(), value.clone());
                            if let Some(message) = change_message {
                                field.insert(
                                    "changeMessage".into(),
                                    json!(message.replace(":value", "%@")),
                                );
                            }
                            if let Some(label) = label {
                                field.insert("label".into(), json!(label));
                            }
                        }
                    }
                }
            }
        }
        self
    }
    /// Replaces all current barcodes with one barcode.
    pub fn barcode(self, barcode: Barcode) -> Self {
        self.property("barcodes", json!([barcode]))
    }
    /// Appends a barcode. The last barcode also becomes the legacy singular barcode.
    pub fn add_barcode(mut self, barcode: Barcode) -> Self {
        array_entry(&mut self.content, "barcodes").push(json!(barcode));
        self
    }
    /// Replaces barcodes with a Wi-Fi QR code and uses the SSID as the default fallback text.
    pub fn wifi_barcode(
        self,
        ssid: &str,
        password: Option<&str>,
        hidden: bool,
        alt_text: Option<&str>,
    ) -> Self {
        self.barcode(
            Barcode::new(BarcodeType::Qr, wifi_uri(ssid, password, hidden))
                .alt_text(alt_text.unwrap_or(ssid)),
        )
    }
    /// Sets the legacy relevance date explicitly, overriding any derived date.
    pub fn relevant_date(self, date: DateTime<FixedOffset>) -> Self {
        self.property("relevantDate", iso(date))
    }
    /// Appends a relevance moment or complete interval.
    pub fn add_relevant_date(mut self, date: RelevantDate) -> Self {
        array_entry(&mut self.content, "relevantDates").push(date.to_content());
        self
    }
    /// Appends a relevance location.
    pub fn add_location(mut self, location: Location) -> Self {
        array_entry(&mut self.content, "locations").push(json!(location));
        self
    }
    /// Appends a beacon, retaining meaningful zero values.
    pub fn add_beacon(mut self, beacon: Beacon) -> Self {
        array_entry(&mut self.content, "beacons").push(json!(beacon));
        self
    }
    /// Adds Wi-Fi credentials to semantics.
    pub fn add_wifi_network(mut self, network: WifiNetwork) -> Self {
        array_entry(object_entry(&mut self.content, "semantics"), "wifiAccess")
            .push(json!(network));
        self
    }
    /// Sets the NFC payload.
    pub fn nfc(self, payload: NfcPayload) -> Self {
        self.property("nfc", json!(payload))
    }
    /// Enables poster event layout with the older event layout as fallback.
    pub fn use_poster_layout(self) -> Self {
        self.property(
            "preferredStyleSchemes",
            json!(["posterEventTicket", "eventTicket"]),
        )
    }
    /// Sets the venue location, dropping altitude and relevance text as PHP does.
    pub fn venue_location(self, location: Location) -> Self {
        self.semantic(
            "venueLocation",
            json!({"latitude": location.latitude, "longitude": location.longitude}),
        )
    }
    /// Sets paired update credentials and appends `/passkit` to the host.
    /// Rejects non-HTTPS hosts and short tokens.
    pub fn web_service(self, host: &str, token: &str) -> Result<Self> {
        if !host.starts_with("https://") || host.trim_start_matches("https://").is_empty() {
            return Err(Error::InvalidPass("web service host must be HTTPS".into()));
        }
        if token.chars().count() < 16 {
            return Err(Error::InvalidPass(
                "authenticationToken must contain at least 16 characters".into(),
            ));
        }
        Ok(self
            .property(
                "webServiceURL",
                format!("{}/passkit", host.trim_end_matches('/')),
            )
            .property("authenticationToken", token))
    }

    string_properties! {
        serial_number => "serialNumber", organization_name => "organizationName", pass_type_identifier => "passTypeIdentifier", team_identifier => "teamIdentifier", description => "description", logo_text => "logoText", app_launch_url => "appLaunchURL", grouping_identifier => "groupingIdentifier",
        change_seat_url => "changeSeatURL", entertainment_url => "entertainmentURL", purchase_additional_baggage_url => "purchaseAdditionalBaggageURL", purchase_lounge_access_url => "purchaseLoungeAccessURL", purchase_wifi_url => "purchaseWifiURL", upgrade_url => "upgradeURL", management_url => "managementURL", register_service_animal_url => "registerServiceAnimalURL", report_lost_bag_url => "reportLostBagURL", request_wheelchair_url => "requestWheelchairURL", track_bags_url => "trackBagsURL", transit_provider_email => "transitProviderEmail", transit_provider_phone_number => "transitProviderPhoneNumber", transit_provider_website_url => "transitProviderWebsiteURL",
        accessibility_url => "accessibilityURL", add_on_url => "addOnURL", bag_policy_url => "bagPolicyURL", contact_venue_email => "contactVenueEmail", contact_venue_phone_number => "contactVenuePhoneNumber", contact_venue_website => "contactVenueWebsite", directions_information_url => "directionsInformationURL", event_logo_text => "eventLogoText", merchandise_url => "merchandiseURL", order_food_url => "orderFoodURL", parking_information_url => "parkingInformationURL", purchase_parking_url => "purchaseParkingURL", sell_url => "sellURL", transfer_url => "transferURL", transit_information_url => "transitInformationURL"
    }
    string_semantics! {
        boarding_group => "boardingGroup", boarding_sequence_number => "boardingSequenceNumber", confirmation_number => "confirmationNumber", departure_location_description => "departureLocationDescription", destination_location_description => "destinationLocationDescription", membership_program_name => "membershipProgramName", membership_program_number => "membershipProgramNumber", priority_status => "priorityStatus", security_screening => "securityScreening", transit_provider => "transitProvider", transit_status => "transitStatus", transit_status_reason => "transitStatusReason", vehicle_name => "vehicleName", vehicle_number => "vehicleNumber", vehicle_type => "vehicleType", boarding_zone => "boardingZone", departure_city_name => "departureCityName", destination_city_name => "destinationCityName", membership_program_status => "membershipProgramStatus", ticket_fare_class => "ticketFareClass", international_documents_verified_declaration_name => "internationalDocumentsVerifiedDeclarationName", departure_location_time_zone => "departureLocationTimeZone", destination_location_time_zone => "destinationLocationTimeZone",
        airline_code => "airlineCode", flight_code => "flightCode", flight_number => "flightNumber", departure_gate => "departureGate", departure_terminal => "departureTerminal", departure_airport_code => "departureAirportCode", departure_airport_name => "departureAirportName", destination_airport_code => "destinationAirportCode", destination_airport_name => "destinationAirportName", destination_gate => "destinationGate", destination_terminal => "destinationTerminal",
        car_number => "carNumber", departure_platform => "departurePlatform", departure_station_name => "departureStationName", destination_platform => "destinationPlatform", destination_station_name => "destinationStationName",
        venue_name => "venueName", venue_entrance => "venueEntrance", venue_entrance_door => "venueEntranceDoor", venue_entrance_gate => "venueEntranceGate", venue_entrance_portal => "venueEntrancePortal", venue_phone_number => "venuePhoneNumber", venue_room => "venueRoom", venue_region_name => "venueRegionName", event_name => "eventName", admission_level => "admissionLevel", admission_level_abbreviation => "admissionLevelAbbreviation", attendee_name => "attendeeName", additional_ticket_attributes => "additionalTicketAttributes", entrance_description => "entranceDescription", genre => "genre", away_team_abbreviation => "awayTeamAbbreviation", away_team_name => "awayTeamName", away_team_location => "awayTeamLocation", home_team_abbreviation => "homeTeamAbbreviation", home_team_name => "homeTeamName", home_team_location => "homeTeamLocation", league_abbreviation => "leagueAbbreviation", league_name => "leagueName", sport_name => "sportName"
    }
    typed_semantics! {
        total_price: Price => "totalPrice", passenger_name: PersonName => "passengerName", departure_location: Location => "departureLocation", destination_location: Location => "destinationLocation", event_type: EventType => "eventType", event_start_date_info: EventDateInfo => "eventStartDateInfo", duration: i64 => "duration", silence_requested: bool => "silenceRequested", tailgating_allowed: bool => "tailgatingAllowed", international_documents_are_verified: bool => "internationalDocumentsAreVerified"
    }
    date_semantics! {
        current_arrival_date => "currentArrivalDate", current_boarding_date => "currentBoardingDate", current_departure_date => "currentDepartureDate", original_arrival_date => "originalArrivalDate", original_boarding_date => "originalBoardingDate", original_departure_date => "originalDepartureDate",
        venue_open_date => "venueOpenDate", venue_close_date => "venueCloseDate", venue_doors_open_date => "venueDoorsOpenDate", venue_gates_open_date => "venueGatesOpenDate", venue_fan_zone_open_date => "venueFanZoneOpenDate", venue_box_office_open_date => "venueBoxOfficeOpenDate", venue_parking_lots_open_date => "venueParkingLotsOpenDate", event_start_date => "eventStartDate", event_end_date => "eventEndDate"
    }
    list_semantics! {
        seats: Seat => "seats", departure_location_security_programs: TransitSecurityProgram => "departureLocationSecurityPrograms", destination_location_security_programs: TransitSecurityProgram => "destinationLocationSecurityPrograms", passenger_eligible_security_programs: TransitSecurityProgram => "passengerEligibleSecurityPrograms", passenger_capabilities: PassengerCapability => "passengerCapabilities", lounge_place_ids: String => "loungePlaceIDs", passenger_airline_ssrs: String => "passengerAirlineSSRs", passenger_information_ssrs: String => "passengerInformationSSRs", passenger_service_ssrs: String => "passengerServiceSSRs", performer_names: String => "performerNames", artist_ids: String => "artistIDs", album_ids: String => "albumIDs", playlist_ids: String => "playlistIDs"
    }
    /// Sets whether sharing is prohibited.
    pub fn sharing_prohibited(self, value: bool) -> Self {
        self.property("sharingProhibited", value)
    }
    /// Sets the strip shine flag, preserving false.
    pub fn suppress_strip_shine(self, value: bool) -> Self {
        self.property("suppressStripShine", value)
    }
    /// Sets the poster header-darkening flag.
    pub fn suppress_header_darkening(self, value: bool) -> Self {
        self.property("suppressHeaderDarkening", value)
    }
    /// Sets automatic poster colors.
    pub fn use_automatic_colors(self, value: bool) -> Self {
        self.property("useAutomaticColors", value)
    }
    /// Sets background color.
    pub fn background_color(self, value: Color) -> Self {
        self.property("backgroundColor", value)
    }
    /// Sets foreground color.
    pub fn foreground_color(self, value: Color) -> Self {
        self.property("foregroundColor", value)
    }
    /// Sets label color.
    pub fn label_color(self, value: Color) -> Self {
        self.property("labelColor", value)
    }
    /// Sets poster footer background color.
    pub fn footer_background_color(self, value: Color) -> Self {
        self.property("footerBackgroundColor", value)
    }
    /// Sets relevance distance in meters.
    pub fn max_distance(self, value: i64) -> Self {
        self.property("maxDistance", value)
    }
    /// Sets associated App Store identifiers.
    pub fn associated_store_identifiers(self, values: impl IntoIterator<Item = u64>) -> Self {
        self.property(
            "associatedStoreIdentifiers",
            json!(values.into_iter().collect::<Vec<_>>()),
        )
    }
    /// Sets auxiliary App Store identifiers.
    pub fn auxiliary_store_identifiers(self, values: impl IntoIterator<Item = u64>) -> Self {
        self.property(
            "auxiliaryStoreIdentifiers",
            json!(values.into_iter().collect::<Vec<_>>()),
        )
    }

    /// Compiles PHP-compatible JSON while retaining vendor extensions.
    pub fn data(&self) -> Result<Value> {
        if self.personalization.is_some() && self.content.get("nfc").is_none_or(|v| v.is_null()) {
            return Err(Error::PersonalizationRequiresNfc);
        }
        let mut content = self.content.clone();
        content.retain(|_, value| present(value));
        if let Some(barcode) = content
            .get("barcodes")
            .and_then(Value::as_array)
            .and_then(|b| b.last())
            .cloned()
        {
            content.insert("barcode".into(), barcode);
        }
        if !content.contains_key("relevantDate")
            && let Some(first) = content
                .get("relevantDates")
                .and_then(Value::as_array)
                .and_then(|d| d.first())
        {
            let date = RelevantDate::from_content(first.clone())?;
            content.insert("relevantDate".into(), json!(iso(date.moment())));
        }
        if let Some(info) = content
            .get_mut("userInfo")
            .and_then(Value::as_object_mut)
            .filter(|v| !v.is_empty())
        {
            info.insert("passType".into(), self.pass_type.into());
        }
        for key in [self.pass_type.as_str(), "posterGeneric"] {
            if let Some(fields) = content.get_mut(key).and_then(Value::as_object_mut) {
                fields.retain(|_, value| present(value));
            }
        }
        if content
            .get("posterGeneric")
            .and_then(Value::as_object)
            .is_some_and(Map::is_empty)
        {
            content.remove("posterGeneric");
        }
        validate(&content, self.pass_type)?;
        Ok(Value::Object(content))
    }
}

fn object_entry<'a>(object: &'a mut Map<String, Value>, key: &str) -> &'a mut Map<String, Value> {
    let value = object.entry(key).or_insert_with(|| json!({}));
    if !value.is_object() {
        *value = json!({});
    }
    match value {
        Value::Object(object) => object,
        _ => unreachable!(),
    }
}
fn array_entry<'a>(object: &'a mut Map<String, Value>, key: &str) -> &'a mut Vec<Value> {
    let value = object.entry(key).or_insert_with(|| json!([]));
    if !value.is_array() {
        *value = json!([]);
    }
    match value {
        Value::Array(array) => array,
        _ => unreachable!(),
    }
}
fn store_field(object: &mut Map<String, Value>, collection: &str, field: FieldContent) {
    let fields = array_entry(object, collection);
    if let Some(existing) = fields
        .iter_mut()
        .find(|v| v.get("key").and_then(Value::as_str) == Some(&field.key))
    {
        *existing = json!(field);
    } else {
        fields.push(json!(field));
    }
}
fn headline(key: &str) -> String {
    let mut spaced = String::new();
    let mut previous_lower = false;
    for c in key.chars() {
        if c == '_' || c == '-' {
            spaced.push(' ');
            previous_lower = false;
            continue;
        }
        if c.is_uppercase() && previous_lower {
            spaced.push(' ');
        }
        spaced.push(c);
        previous_lower = c.is_lowercase() || c.is_numeric();
    }
    spaced
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
fn present(value: &Value) -> bool {
    !value.is_null() && value.as_str() != Some("") && !value.as_array().is_some_and(Vec::is_empty)
}

fn validate(content: &Map<String, Value>, pass_type: PassType) -> Result<()> {
    let invalid = |field: &str| Error::InvalidPass(format!("missing or invalid {field}"));
    for field in [
        "description",
        "organizationName",
        "passTypeIdentifier",
        "serialNumber",
        "teamIdentifier",
    ] {
        if content
            .get(field)
            .and_then(Value::as_str)
            .is_none_or(|s| s.trim().is_empty())
        {
            return Err(invalid(field));
        }
    }
    if content.get("formatVersion").and_then(Value::as_u64) != Some(1) {
        return Err(invalid("formatVersion"));
    }
    for field in [
        "sharingProhibited",
        "suppressStripShine",
        "suppressHeaderDarkening",
        "useAutomaticColors",
    ] {
        if content.get(field).is_some_and(|v| !v.is_boolean()) {
            return Err(invalid(field));
        }
    }
    for field in [
        "associatedStoreIdentifiers",
        "auxiliaryStoreIdentifiers",
        "preferredStyleSchemes",
    ] {
        if content.get(field).is_some_and(|v| !v.is_array()) {
            return Err(invalid(field));
        }
    }
    for field in [
        "logoText",
        "appLaunchURL",
        "groupingIdentifier",
        "webServiceURL",
        "authenticationToken",
        "footerBackgroundColor",
        "changeSeatURL",
        "entertainmentURL",
        "purchaseAdditionalBaggageURL",
        "purchaseLoungeAccessURL",
        "purchaseWifiURL",
        "upgradeURL",
        "managementURL",
        "registerServiceAnimalURL",
        "reportLostBagURL",
        "requestWheelchairURL",
        "trackBagsURL",
        "transitProviderEmail",
        "transitProviderPhoneNumber",
        "transitProviderWebsiteURL",
        "accessibilityURL",
        "addOnURL",
        "bagPolicyURL",
        "contactVenueEmail",
        "contactVenuePhoneNumber",
        "contactVenueWebsite",
        "directionsInformationURL",
        "eventLogoText",
        "merchandiseURL",
        "orderFoodURL",
        "parkingInformationURL",
        "purchaseParkingURL",
        "sellURL",
        "transferURL",
        "transitInformationURL",
    ] {
        if content.get(field).is_some_and(|v| !v.is_string()) {
            return Err(invalid(field));
        }
    }
    if content
        .get("userInfo")
        .is_some_and(|v| !v.is_object() && !v.is_array())
    {
        return Err(invalid("userInfo"));
    }
    if content.contains_key("webServiceURL") != content.contains_key("authenticationToken") {
        return Err(invalid("webServiceURL/authenticationToken pair"));
    }
    if content
        .get("authenticationToken")
        .and_then(Value::as_str)
        .is_some_and(|t| t.chars().count() < 16)
    {
        return Err(invalid("authenticationToken"));
    }
    if content
        .get("webServiceURL")
        .and_then(Value::as_str)
        .is_some_and(|u| !u.starts_with("https://"))
    {
        return Err(invalid("webServiceURL must use HTTPS"));
    }
    let styles = [
        PassType::BoardingPass,
        PassType::Coupon,
        PassType::EventTicket,
        PassType::StoreCard,
        PassType::Generic,
    ];
    if styles
        .into_iter()
        .filter(|kind| content.contains_key(kind.as_str()))
        .count()
        != 1
    {
        return Err(invalid("pass style"));
    }
    let block = content
        .get(pass_type.as_str())
        .and_then(Value::as_object)
        .ok_or_else(|| invalid(pass_type.as_str()))?;
    if pass_type == PassType::BoardingPass {
        let transit = block
            .get("transitType")
            .cloned()
            .ok_or_else(|| invalid("boardingPass.transitType"))?;
        serde_json::from_value::<TransitType>(transit)
            .map_err(|_| invalid("boardingPass.transitType"))?;
    }
    for (name, block) in [
        (pass_type.as_str(), Some(block)),
        (
            "posterGeneric",
            content.get("posterGeneric").and_then(Value::as_object),
        ),
    ] {
        if let Some(block) = block {
            for key in [
                "headerFields",
                "primaryFields",
                "secondaryFields",
                "auxiliaryFields",
                "footerFields",
                "backFields",
            ] {
                if block.get(key).is_some_and(|v| !v.is_array()) {
                    return Err(invalid(&format!("{name}.{key}")));
                }
            }
        }
    }
    Ok(())
}

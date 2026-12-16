---
title: Attaching Wi-Fi credentials
weight: 5
---

There are two ways to ship Wi-Fi credentials on a pass. Pick the one that matches how users should join.

- The `wifiAccess` semantic tag adds a "Join Wi-Fi network" button in the holder's Wallet app when the pass is relevant. This is Apple-only and supports fewer pass types.
- A Wi-Fi QR code lets anyone scan the pass with a phone camera to join. It works across platforms without relevance or entitlements.

## Option 1: the wifiAccess semantic tag

Call `add_wifi_network()` with a `WifiNetwork`. Repeat the call to attach several networks:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, WifiNetwork};

let builder = ApplePassBuilder::event_ticket()
    .add_wifi_network(WifiNetwork::new("SheaStadium-Guest", "welcome1965"))
    .add_wifi_network(WifiNetwork::new("SheaStadium-VIP", "backstage1965"));
# let payload = builder.organization_name("Spatie").description("Ticket").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["semantics"]["wifiAccess"][0]["ssid"], "SheaStadium-Guest");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

### When the button actually surfaces

Apple only exposes the button when the pass is contextually relevant. Add a relevant date and location as described in [Pass relevance](pass-relevance.md).

Boarding passes render the button on iOS 12+, and event tickets on iOS 13+. Other styles can carry the field without displaying a button.

### What networks it supports

- WPA2/WPA3 personal with a pre-shared key
- Not WPA-Enterprise username/password authentication
- Hidden SSIDs, provided the SSID matches exactly

## Option 2: a Wi-Fi QR code

Call `wifi_barcode()` with the SSID, optional password, hidden-network flag, and optional alternate text:

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, FieldType};

let builder = ApplePassBuilder::generic()
    .organization_name("Spatie")
    .description("Guest Wi-Fi")
    .add_field(FieldType::Primary, "ssid", "Spatie Guest")
    .add_field(FieldType::Secondary, "password", "welcome")
    .wifi_barcode("Spatie Guest", Some("welcome"), false, Some("Scan to join"));
# let payload = builder.pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert!(payload["barcode"]["message"].as_str().unwrap().starts_with("WIFI:"));
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

Use `None` for an open network's password. Set the hidden-network flag to `true` for a hidden SSID. Without alternate text, the barcode displays the SSID.

Google's `GooglePassBuilder::set_wifi_barcode()` takes the same arguments. The builder escapes reserved characters in the Wi-Fi URI.

This works well when other people scan your pass, such as a guest joining your home network from the pass displayed on your phone.

## Security considerations

With either approach, the password lives in plain text inside the pass. Exports, attachments, and backups can expose it. Use credentials intended to be shared, not corporate network credentials.

Changing the password means [updating the pass](../basic-usage/updating-a-pass.md). Devices that already joined keep their cached password until they forget the network.

## Apple's reference

The first approach uses the [`wifiAccess` semantic tag](https://developer.apple.com/documentation/walletpasses/semantictagtype/wifiaccess). Apple's [Semantic Tags reference](https://developer.apple.com/documentation/walletpasses/semantictags) lists the other tags.

The barcode approach uses the [Wi-Fi URI format](https://en.wikipedia.org/wiki/QR_code#Joining_a_Wi-Fi_network) understood by Android and iOS cameras.

## Try it

The [Wi-Fi pass demo](https://mobile-pass-demo.spatie.be/wifi-pass) accepts an SSID and password and generates a pass. It runs the PHP package and uses the QR-code approach. Its source is in [spatie/laravel-mobile-pass-demo](https://github.com/spatie/laravel-mobile-pass-demo).

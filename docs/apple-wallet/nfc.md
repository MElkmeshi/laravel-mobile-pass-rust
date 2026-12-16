---
title: NFC passes
weight: 4
---

Apple Wallet passes can carry an NFC payload that's transmitted when the pass is held up to a compatible reader. Use it for tap-to-redeem loyalty cards, transit passes, or access control.

NFC is Apple-only. Google Wallet manages its own NFC flow and doesn't expose equivalent fields here.

## Apple approval is required

Apple gates NFC behind the PassKit NFC Credentials Entitlement. Apply to Apple and describe your use case before shipping NFC passes. Without approval, you can still build a valid bundle, but the iPhone won't transmit its payload.

## Setting an NFC payload

```rust
use spatie_mobile_pass::apple::{ApplePassBuilder, NfcPayload};

let builder = ApplePassBuilder::store_card()
    .nfc(NfcPayload::new("TICKET-12345", "your-base64-p256-public-key"));
# let payload = builder.organization_name("Spatie").description("Member card").pass_type_identifier("pass.be.spatie").team_identifier("TEAM123").data()?;
# assert_eq!(payload["nfc"]["message"], "TICKET-12345");
# Ok::<(), spatie_mobile_pass::apple::Error>(())
```

`message` is the string the reader receives. Keep it under 64 bytes.

`encryption_public_key` is an ECC P-256 public key in base64-encoded X.509 SubjectPublicKeyInfo format. Generate it alongside your reader software. The placeholder above only demonstrates payload construction, not a working NFC key.

Set `requires_authentication` to require Face ID or Touch ID before the device transmits the payload:

```rust
use spatie_mobile_pass::apple::NfcPayload;

let nfc = NfcPayload {
    requires_authentication: true,
    ..NfcPayload::new("TICKET-12345", "your-base64-p256-public-key")
};
# assert!(nfc.requires_authentication);
```

See Apple's [Pass.NFC](https://developer.apple.com/documentation/walletpasses/pass/nfc-data.dictionary) reference for the full field specification.

---
title: Getting credentials from Google
weight: 6
---

To generate passes for Google Wallet you need two things from Google. A service account key lets the package call the Wallet API on your behalf. An issuer ID is Google's label for your organization.

You get both by enrolling as an issuer in the Google Pay & Wallet Business Console.

## Create a GCP project and enable the Wallet API

1. Head to the [Google Cloud Console](https://console.cloud.google.com) and create a new project or pick an existing one.
2. In the API library, search for "Google Wallet API" and click Enable.

## Create a service account

1. In the GCP console, go to IAM & Admin, then Service Accounts.
2. Click "Create Service Account". Give it a descriptive name like "Laravel Mobile Pass".
3. When asked about roles, skip the project-level role. Finish creating the account.
4. Open the service account, go to the Keys tab, click Add Key, then Create new key. Choose JSON. A `.json` file will download. Keep it safe.

## Register as a Wallet issuer

1. Head to the [Google Pay & Wallet Business Console](https://pay.google.com/business/console) and sign in.
2. Pick Google Wallet API and accept the terms.
3. Once your issuer account is created, grab the numeric Issuer ID from the top of the page.
4. Under Users, invite the email address of the service account you just created, and grant it the Developer role. This authorizes it to manage passes on your issuer account.

## Configure environment variables

Set the issuer ID and point the package at the key file:

```dotenv
MOBILE_PASS_GOOGLE_ISSUER_ID=3388000000022000000
MOBILE_PASS_GOOGLE_KEY_PATH=/absolute/path/to/service-account.json
MOBILE_PASS_GOOGLE_ORIGINS=https://example.com
```

If you'd rather not put the file on disk, inline the key contents instead. `MOBILE_PASS_GOOGLE_KEY` accepts either raw JSON or base64-encoded JSON. The package detects the format.

To base64-encode the file on macOS:

```bash
base64 -i path/to/service-account.json | pbcopy
```

Store the result in `MOBILE_PASS_GOOGLE_KEY` and leave `MOBILE_PASS_GOOGLE_KEY_PATH` empty. Configure one source, not both. `MOBILE_PASS_GOOGLE_ORIGINS` accepts comma-separated origins for save links.

## Verifying save/remove callbacks

When a user saves or removes a pass, Google sends a signed request to your app using the [ECv2SigningOnly](https://developers.google.com/wallet/generic/use-cases/use-callbacks-for-saves-and-deletions) protocol. The package verifies that signature against Google's published root keys, so there's no signing key to copy into your environment.

The verifier also needs your issuer ID. It checks the `recipientId` baked into the signed payload against it. With `MOBILE_PASS_GOOGLE_ISSUER_ID` set and the provider registered, the callback endpoint is `POST /passkit/v1/google/callbacks`. A configured route prefix goes before `/passkit/v1`.

Allow outbound HTTPS requests to `pay.google.com` so the verifier can fetch Google's root keys. See [Events](advanced-usage/events.md) for the callback flow.

Keep the service account key out of version control.

---
title: Introduction
weight: 1
---

The package supports the pass types Apple Wallet and Google Wallet accept. Pick the style that matches the pass you're issuing. Each builder has setters for its platform, and the stored `MobilePass` handles delivery and expiration.

Apple and Google don't name the equivalents the same way:

| Apple constructor on `ApplePassBuilder` | Google `PassKind` | Typical use |
| --- | --- | --- |
| `airline()` | `Boarding` | Flight boarding passes |
| `train()` | Not available | Train boarding passes |
| `event_ticket()` | `EventTicket` | Concerts, festivals, sports events |
| `coupon()` | `Offer` | Discount codes, limited-time offers |
| `store_card()` | `Loyalty` | Loyalty cards, membership programs |
| `generic()` | `Generic` | Other passes |

Apple types live in `spatie_mobile_pass::apple`. Google types live in `spatie_mobile_pass::google`. If you want to support both wallets for the same ticket, build a separate pass for each platform.

Each page in this section walks through one pass type for Apple and Google. For the full workflow, see [Generating your first pass](../basic-usage/generating-your-first-pass.md).

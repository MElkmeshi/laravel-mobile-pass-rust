---
title: Expiring passes
weight: 7
---

The concert ends, the coupon gets redeemed, or the gift card runs dry. Call `expire()` on the stored model when the pass is no longer valid:

```rust,no_run
# async fn expire(mut mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
mobile_pass.expire().await?;
# Ok(())
# }
```

For Apple, the package sets `voided` to `true`, stamps `expirationDate` with the current time, and dispatches the update push. Wallet grays the pass out.

For Google, it patches `state=EXPIRED` on the Object. Google sends the update to the user's device.

The package also sets `expired_at` on the row, so you can filter expired passes out of your own queries:

```rust,no_run
# async fn active() -> laravel::Result<()> {
use spatie_mobile_pass::MobilePass;

let active_passes = MobilePass::query()
    .filter(MobilePass::expired_at.is_null())
    .get().await?;
# let _ = active_passes;
# Ok(())
# }
```

Neither platform lets you remove a pass from the user's device remotely. Expiration marks it as no longer useful and stops Wallet from surfacing it at relevant moments. The user decides when to delete it.

---
title: Retrieving mobile passes
weight: 6
---

Once you've associated a pass with an application model, use the native ORM or `PassStore` to retrieve it. See [Generating your first pass](generating-your-first-pass.md#associating-a-pass-with-a-model) for owner fields.

## Fetching Apple or Google passes

Filter by the typed platform column:

```rust,no_run
# async fn passes() -> laravel::Result<()> {
use spatie_mobile_pass::{MobilePass, Platform};

let apple_passes = MobilePass::query()
    .filter(MobilePass::model_type.eq("users") & MobilePass::model_id.eq(42))
    .filter(MobilePass::platform.eq(Platform::Apple))
    .get().await?;

let first_google_ticket = MobilePass::query()
    .filter(MobilePass::model_type.eq("users") & MobilePass::model_id.eq(42))
    .filter(MobilePass::platform.eq(Platform::Google))
    .filter(MobilePass::pass_type.eq("eventTicket"))
    .first().await?;
# let _ = (apple_passes, first_google_ticket);
# Ok(())
# }
```

The stored type names are `boardingPass`, `eventTicket`, `coupon`, `storeCard`, and `generic`. Google offers use `coupon`, and Google loyalty passes use `storeCard`.

## Fetching all passes

Resolve the configured store to retrieve all passes belonging to one model:

```rust,no_run
# async fn passes() -> laravel::Result<()> {
use spatie_mobile_pass::PassStore;

let store = laravel::resolve::<dyn PassStore>().await?;
let mobile_passes = store.for_model("users", 42).await?;
let first_pass = mobile_passes.first();
# let _ = first_pass;
# Ok(())
# }
```

`for_model()` returns passes in creation order. The native query builder lets you add other filters, ordering, and limits. Use the same `model_type` value you chose when associating the pass.

---
title: Updating a pass
weight: 5
---

Seat assignments shift, gates change, and loyalty balances go up. Update the stored `MobilePass` and the package handles the platform-specific push.

The [live demo](https://mobile-pass-demo.spatie.be) shows the update flow. It runs the PHP package. Install a pass on your iPhone and use "simulate change" to watch Wallet fetch the new version.

## Apple

Use `update_field()` on the stored model. It replaces the field value and saves it:

```rust,no_run
# async fn update(mut mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
mobile_pass.update_field("seat", "13A", None, None).await?;
# Ok(())
# }
```

Every matching key is updated, including keys repeated across classic and [poster zones](../apple-wallet/field-zones.md).

The package sends an APNs notification. Apple pings the device, and the device fetches the new pass from your server. Configure a public HTTPS web service host and a secret before issuing updatable passes.

To show a notification on the device, supply a change message:

```rust,no_run
# async fn update(mut mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
mobile_pass.update_field(
    "seat", "13A", Some("Your seat was changed to :value"), None,
).await?;
# Ok(())
# }
```

The builder translates `:value` to Apple's `%@` placeholder. The message stays on the field for future changes until you replace it.

To change several fields and save once, restore the builder and pass its state back to the store:

```rust,no_run
# async fn update(mut mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
use spatie_mobile_pass::PassStore;

let state = mobile_pass.builder().await?
    .update_field("seat", "13A", None, None)
    .update_field("gate", "D68", None, None)
    .state()?;

laravel::resolve::<dyn PassStore>().await?.update(
    &mut mobile_pass, state.content,
    serde_json::to_value(state.images)?,
    Some(serde_json::to_value(state.locales)?),
).await?;
# Ok(())
# }
```

## Google

Google passes don't use `update_field()`. Change the Object payload in `content` and save it through the native ORM:

```rust,no_run
# async fn update(mut mobile_pass: spatie_mobile_pass::MobilePass) -> laravel::Result<()> {
use laravel::model::update;

let mut content = mobile_pass.content.clone();
content["googleObjectPayload"]["ticketHolderName"] = "John Winston Lennon".into();
update!(mobile_pass { content }).await?;
# Ok(())
# }
```

The update job calls the Google notification action, which PATCHes the Object. Google then distributes the change to devices.

## Running update pushes asynchronously

Both platforms use `PushPassUpdateJob`. With no queue connection configured, it runs on the `sync` connection in the current process. Errors surface immediately and no worker is needed.

For bulk updates or higher traffic, set a queue connection and queue name:

```dotenv
MOBILE_PASS_QUEUE_CONNECTION=redis
MOBILE_PASS_QUEUE_NAME=wallet
```

Your application must configure that Laravel queue connection and run its worker. Jobs reload the latest stored content when they execute. Configure retries and failure handling in your application's queue setup.

## Customising the update action

Implement the relevant `WalletActions` method to wrap or replace an update push. Use `UpdateDispatcher` when you need a different dispatch policy. See [Customizing actions](../advanced-usage/customizing-actions.md).

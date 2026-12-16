//! Queued pass updates, replaceable through `UpdateDispatcher`.

use crate::{Config, MobilePass, PassStore, Platform, WalletActions};
use async_trait::async_trait;
use laravel::container::Inject;
use laravel::event::{Event, listener};
use laravel::model::Updated;
use laravel::queue::{Queueable, job};
use laravel::str::Uuid;

/// A durable update that reloads current content when the worker executes it.
#[derive(Debug, Queueable)]
pub struct PushPassUpdateJob {
    /// Database key of the pass to refresh.
    pub mobile_pass_id: Uuid,
}

#[job(name = "spatie.mobile-pass.push-update")]
impl PushPassUpdateJob {
    /// Execute the configured wallet-specific action.
    pub async fn handle(
        self,
        store: Inject<dyn PassStore>,
        actions: Inject<dyn WalletActions>,
    ) -> laravel::Result<()> {
        let Some(pass) = store.find(self.mobile_pass_id).await? else {
            return Ok(());
        };
        match pass.platform {
            Platform::Apple => actions.notify_apple_of_pass_update(&pass).await,
            Platform::Google => actions.notify_google_of_pass_update(&pass).await,
        }
    }
}

/// Controls dispatch so applications can replace the job as well as its actions.
#[async_trait]
pub trait UpdateDispatcher: Send + Sync + std::fmt::Debug {
    /// Dispatch an update using the application's own queue policy.
    async fn dispatch(&self, pass_id: Uuid) -> laravel::Result<()>;
}

/// Dispatches the bundled job with the configured connection and queue.
#[derive(Debug)]
pub struct DefaultUpdateDispatcher;

#[async_trait]
impl UpdateDispatcher for DefaultUpdateDispatcher {
    async fn dispatch(&self, pass_id: Uuid) -> laravel::Result<()> {
        let app_config = laravel::config();
        let config = app_config.section::<Config>();
        let connection = if config.queue_connection.is_empty() {
            "sync"
        } else {
            &config.queue_connection
        };
        PushPassUpdateJob {
            mobile_pass_id: pass_id,
        }
        .dispatch()
        .on_connection(connection)
        .on_queue(&config.queue_name)
        .await?;
        Ok(())
    }
}

#[listener]
pub(crate) async fn push_updated_pass(
    event: Event<Updated<MobilePass>>,
    dispatcher: Inject<dyn UpdateDispatcher>,
) -> laravel::Result<()> {
    dispatcher.dispatch(event.model.id).await
}

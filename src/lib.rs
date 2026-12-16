#![doc = include_str!("../README.md")]

use spatie_package_tools::Package;

pub mod actions;
pub mod apple;
pub mod config;
pub mod events;
pub mod google;
pub mod http;
pub mod jobs;
pub mod models;
pub mod store;
pub mod wallet;
pub use actions::{DefaultWalletActions, WalletActions};
pub use config::Config;
pub use jobs::{DefaultUpdateDispatcher, PushPassUpdateJob, UpdateDispatcher};
pub use models::{MobilePass, Platform};
pub use store::{DatabaseStore, NewPass, PassStore};
pub use wallet::{save_apple, save_google};

/// Register the package's defaults and service with the application.
pub fn service_provider() -> Package {
    Package::new("mobile-pass")
        .config(|config, env| {
            config.discover(env!("CARGO_CRATE_NAME"), env);
        })
        .migrations(spatie_package_tools::migrations!("database/migrations"))
        .register(|app| {
            use std::sync::Arc;
            app.singleton_as(async |_| Ok(Arc::new(DatabaseStore) as Arc<dyn PassStore>));
            app.singleton_as(
                async |_| Ok(Arc::new(DefaultWalletActions) as Arc<dyn WalletActions>),
            );
            app.singleton_as(async |_| {
                Ok(Arc::new(DefaultUpdateDispatcher) as Arc<dyn UpdateDispatcher>)
            });
            app.singleton(async |app| wallet::google_signer(app.config().section::<Config>()));
            app.singleton(async |app| {
                let signer = app.resolve::<google::GoogleJwtSigner>().await?;
                Ok(
                    google::GoogleWalletClient::new((*signer).clone()).with_http(
                        reqwest::Client::new(),
                        &app.config().section::<Config>().google_api_base_url,
                    ),
                )
            });
            app.singleton(async |app| {
                Ok(google::GoogleCallbackVerifier::new(
                    &app.config().section::<Config>().google_issuer_id,
                ))
            });
            app.discover(env!("CARGO_CRATE_NAME"));
            if app.config().section::<Config>().routes {
                let prefix = app.config().section::<Config>().route_prefix.clone();
                app.routing()
                    .routes(move |router| http::routes(router, &prefix));
            }
        })
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}

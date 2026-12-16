#![doc = include_str!("../README.md")]

use laravel::config::Section;
use spatie_package_tools::Package;

/// Package settings that applications can override during configuration.
#[derive(Clone, Debug, Section)]
pub struct Config {
    /// Whether the package is enabled.
    #[env("{{env_prefix}}_ENABLED", default = true)]
    pub enabled: bool,
}

/// An injectable service initialized from the application's final package settings.
#[derive(Debug)]
pub struct Service {
    /// Whether the service is enabled.
    pub enabled: bool,
}

/// Register the package's defaults and service with the application.
pub fn service_provider() -> Package {
    Package::new("{{package_name}}")
        .config(|config, env| {
            config.discover(env!("CARGO_CRATE_NAME"), env);
        })
        .register(|app| {
            app.singleton(async |app| {
                Ok(Service {
                    enabled: app.config().section::<Config>().enabled,
                })
            });
        })
}

#[cfg(doctest)]
mod guide {
    include!(concat!(env!("OUT_DIR"), "/documentation.rs"));
}

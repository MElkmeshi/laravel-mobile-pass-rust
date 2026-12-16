//! Package registration through the native application lifecycle.

use laravel::container::Inject;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use {{crate_import}}::{Config, Service, service_provider};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/host", async |service: Inject<Service>| {
                    if service.enabled {
                        "enabled"
                    } else {
                        "disabled"
                    }
                });
            });
        })
}

fn create() -> Application {
    configure().create()
}

#[laravel::test(app = create)]
async fn registers_package_defaults(app: Application) {
    assert!(app.config().section::<Config>().enabled);
    app.get("/host").await.assert_ok().assert_see("enabled");
}

#[laravel::test]
async fn environment_settings_reach_the_service() {
    let enabled_key = "{{env_prefix}}_ENABLED";
    let app = configure().with_env(enabled_key, "false").create();

    app.get("/host").await.assert_ok().assert_see("disabled");
}

#[laravel::test]
async fn application_configuration_overrides_environment_settings() {
    let app = configure()
        .with_env("{{env_prefix}}_ENABLED", "false")
        .with_config(|config, _| {
            config.section_mut::<Config>().enabled = true;
        })
        .create();

    app.get("/host").await.assert_ok().assert_see("enabled");
}

#[laravel::test]
#[should_panic(expected = "{{env_prefix}}_ENABLED")]
fn malformed_environment_settings_stop_startup() {
    configure()
        .with_env("{{env_prefix}}_ENABLED", "not-a-boolean")
        .create();
}

#[laravel::test]
async fn application_services_override_package_bindings() {
    let app = configure()
        .with_services(|services| {
            services.instance(Service { enabled: false });
        })
        .create();

    assert!(app.config().section::<Config>().enabled);
    app.get("/host").await.assert_ok().assert_see("disabled");
}

#[laravel::test(app = create)]
async fn service_swaps_reach_routed_requests(app: Application) {
    app.swap(Service { enabled: false });

    app.get("/host").await.assert_ok().assert_see("disabled");
}

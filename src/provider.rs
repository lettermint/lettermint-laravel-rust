use laravel::config::mail::{CustomMailer, MailerConfig};
use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::mail::{Drivers, MailerDefinition};
use lettermint::Lettermint;

use crate::http::LaravelTransport;
use crate::{ConfigError, DRIVER, LettermintConfig, LettermintMailer, LettermintTransport};

/// Registers the `lettermint` mail driver and mailer, the Lettermint client and the webhook
/// endpoint.
///
/// ```no_run
/// use std::process::ExitCode;
///
/// use laravel::Application;
/// use lettermint_laravel::LettermintServiceProvider;
///
/// fn main() -> ExitCode {
///     Application::configure()
///         .with_providers(|providers| {
///             providers.add(LettermintServiceProvider);
///         })
///         .run()
/// }
/// ```
///
/// The provider:
///
/// - reads the [`LettermintConfig`] section from the environment;
/// - adds a mailer named `lettermint` that uses the `lettermint` driver, so `MAIL_MAILER=lettermint`
///   sends all email through Lettermint. It doesn't change the default mailer itself;
/// - registers a [`Lettermint`] client as a singleton, built from the config;
/// - registers `POST /{prefix}/webhook`, unless `LETTERMINT_WEBHOOK_ENABLED` is `false`.
#[derive(Debug, Clone, Copy, Default)]
pub struct LettermintServiceProvider;

impl ServiceProvider for LettermintServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(LettermintConfig::from_env(env));
        config
            .mail
            .add_mailer(DRIVER, LettermintMailer::from_env(env));
    }

    fn register(&self, app: &mut Registrar) {
        register(app.mail());

        app.singleton(|app| async move {
            client(app.config().section::<LettermintConfig>())
                .map_err(|error| laravel::Error::new(500, error))
        });

        let webhooks = &app.config().section::<LettermintConfig>().webhooks;
        if webhooks.enabled {
            let path = webhooks.path();
            app.routing().routes(move |route| {
                route.post(&path, crate::webhooks::handle);
            });
        }
    }
}

/// Registers only the `lettermint` mail driver, for an application that configures everything
/// else itself.
pub fn register(drivers: &mut Drivers) {
    drivers.extend(DRIVER, async |app, definition| {
        let mailer =
            mailer_settings(&definition).map_err(|error| laravel::Error::new(500, error))?;

        LettermintTransport::new(app.config().section::<LettermintConfig>(), mailer)
            .map_err(|error| laravel::Error::new(500, error))
    });
}

/// The mailer's settings, or the defaults for a mailer configured without them.
fn mailer_settings(definition: &MailerDefinition) -> Result<LettermintMailer, ConfigError> {
    if let MailerConfig::Custom(CustomMailer { settings: None, .. }) = definition.config() {
        return Ok(LettermintMailer::default());
    }

    definition
        .settings::<LettermintMailer>()
        .cloned()
        .map_err(|_| ConfigError::InvalidMailerSettings(definition.name().to_owned()))
}

/// A Lettermint client built from the config, which sends its requests with Laravel's HTTP
/// client.
///
/// The service provider registers one as a singleton. Resolve it with
/// [`client`](crate::client()) or inject it with `Inject<Lettermint>`.
///
/// # Errors
///
/// Fails when the SDK rejects the config, such as an invalid base URL.
pub fn client(config: &LettermintConfig) -> Result<Lettermint, ConfigError> {
    let mut builder = Lettermint::builder()
        .base_url(&config.base_url)
        .timeout(config.timeout)
        .transport(LaravelTransport::default());
    if let Some(token) = &config.project_token {
        builder = builder.sending_token(token);
    }
    if let Some(token) = &config.team_token {
        builder = builder.team_token(token);
    }

    Ok(builder.build()?)
}

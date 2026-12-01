use std::fmt;
use std::time::Duration;

use laravel::config::Env;
use laravel::config::mail::MailerConfig;

/// The name of the mail driver, and of the mailer the service provider adds.
pub const DRIVER: &str = "lettermint";

/// The `lettermint` config section: the API tokens, the request timeout and the webhook endpoint.
///
/// The [service provider](crate::LettermintServiceProvider) reads it from the environment with
/// [`from_env`](Self::from_env):
///
/// | Field | Variable | Default |
/// | --- | --- | --- |
/// | `project_token` | `LETTERMINT_PROJECT_TOKEN` | None |
/// | `team_token` | `LETTERMINT_TEAM_TOKEN` | None |
/// | `timeout` | `LETTERMINT_TIMEOUT`, in seconds | 15 seconds |
/// | `base_url` | | `https://api.lettermint.co/v1` |
/// | `webhooks` | See [`WebhookConfig`] | |
///
/// To change it in code, replace the section in the application's config callback:
///
/// ```
/// use laravel::Application;
/// use lettermint_laravel::{LettermintConfig, LettermintServiceProvider};
///
/// Application::configure()
///     .with_providers(|providers| {
///         providers.add(LettermintServiceProvider);
///     })
///     .with_config(|config, _| {
///         config.section_mut::<LettermintConfig>().timeout = std::time::Duration::from_secs(30);
///     });
/// ```
#[derive(Clone)]
#[non_exhaustive]
pub struct LettermintConfig {
    /// The project sending token (`lm_…`), used by the mail transport and
    /// `lettermint.emails()`.
    pub project_token: Option<String>,
    /// The Team API token (`lm_team_…`), used by every other part of the client.
    pub team_token: Option<String>,
    /// The API base URL.
    pub base_url: String,
    /// How long one API request may take, including reading the response.
    pub timeout: Duration,
    /// The webhook endpoint.
    pub webhooks: WebhookConfig,
}

impl Default for LettermintConfig {
    fn default() -> Self {
        Self {
            project_token: None,
            team_token: None,
            base_url: lettermint::DEFAULT_BASE_URL.to_owned(),
            timeout: Duration::from_secs(15),
            webhooks: WebhookConfig::default(),
        }
    }
}

impl LettermintConfig {
    /// Reads the section from the environment, starting from its defaults. Empty tokens count
    /// as not set.
    #[must_use]
    pub fn from_env(env: &Env) -> Self {
        let defaults = Self::default();
        Self {
            project_token: token(env, "LETTERMINT_PROJECT_TOKEN"),
            team_token: token(env, "LETTERMINT_TEAM_TOKEN"),
            timeout: env
                .get::<f64>("LETTERMINT_TIMEOUT")
                .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
                .unwrap_or(defaults.timeout),
            webhooks: WebhookConfig::from_env(env),
            ..defaults
        }
    }
}

impl fmt::Debug for LettermintConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LettermintConfig")
            .field(
                "project_token",
                &self.project_token.as_ref().map(|_| "[redacted]"),
            )
            .field(
                "team_token",
                &self.team_token.as_ref().map(|_| "[redacted]"),
            )
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("webhooks", &self.webhooks)
            .finish()
    }
}

/// The webhook endpoint's settings.
///
/// | Field | Variable | Default |
/// | --- | --- | --- |
/// | `enabled` | `LETTERMINT_WEBHOOK_ENABLED` | `true` |
/// | `secret` | `LETTERMINT_WEBHOOK_SECRET` | None |
/// | `prefix` | `LETTERMINT_WEBHOOK_PREFIX` | `lettermint` |
/// | `tolerance` | `LETTERMINT_WEBHOOK_TOLERANCE`, in seconds | 300 seconds |
#[derive(Clone)]
#[non_exhaustive]
pub struct WebhookConfig {
    /// Whether the service provider registers `POST /{prefix}/webhook`. Turn it off to register
    /// [`webhooks::handle`](crate::webhooks::handle) on a route of your own.
    pub enabled: bool,
    /// The webhook's signing secret, including its `whsec_` prefix.
    pub secret: Option<String>,
    /// The first segment of the endpoint's path.
    pub prefix: String,
    /// How far the signed timestamp may be from the current time.
    pub tolerance: Duration,
}

impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            secret: None,
            prefix: "lettermint".to_owned(),
            tolerance: lettermint::DEFAULT_TOLERANCE,
        }
    }
}

impl WebhookConfig {
    /// Reads the settings from the environment, starting from their defaults.
    #[must_use]
    pub fn from_env(env: &Env) -> Self {
        let defaults = Self::default();
        Self {
            enabled: env
                .get("LETTERMINT_WEBHOOK_ENABLED")
                .unwrap_or(defaults.enabled),
            secret: token(env, "LETTERMINT_WEBHOOK_SECRET"),
            prefix: env
                .get("LETTERMINT_WEBHOOK_PREFIX")
                .unwrap_or(defaults.prefix),
            tolerance: env
                .get::<u64>("LETTERMINT_WEBHOOK_TOLERANCE")
                .map_or(defaults.tolerance, Duration::from_secs),
        }
    }

    /// The endpoint's path, `/{prefix}/webhook`.
    #[must_use]
    pub fn path(&self) -> String {
        match self.prefix.trim_matches('/') {
            "" => "/webhook".to_owned(),
            prefix => format!("/{prefix}/webhook"),
        }
    }
}

impl fmt::Debug for WebhookConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebhookConfig")
            .field("enabled", &self.enabled)
            .field("secret", &self.secret.as_ref().map(|_| "[redacted]"))
            .field("prefix", &self.prefix)
            .field("tolerance", &self.tolerance)
            .finish()
    }
}

/// The settings of one mailer that sends through Lettermint.
///
/// Add a mailer with [`Mail::add_mailer`](laravel::config::mail::Mail::add_mailer). Each mailer
/// can send through its own Lettermint route:
///
/// ```
/// use laravel::config::mail::Mail;
/// use lettermint_laravel::LettermintMailer;
///
/// let mut mail = Mail::default();
/// mail.add_mailer("marketing", LettermintMailer::new().route("marketing"));
/// mail.add_mailer("transactional", LettermintMailer::new().route("transactional"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct LettermintMailer {
    /// The route the mailer sends through, or `None` for the project's default route.
    pub route: Option<String>,
}

impl LettermintMailer {
    /// A mailer that sends through the project's default route.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Reads the route from `LETTERMINT_ROUTE_ID`, for the `lettermint` mailer that the service
    /// provider adds.
    #[must_use]
    pub fn from_env(env: &Env) -> Self {
        Self {
            route: token(env, "LETTERMINT_ROUTE_ID"),
        }
    }

    /// Sends through this route.
    #[must_use]
    pub fn route(mut self, route: impl Into<String>) -> Self {
        self.route = Some(route.into()).filter(|route: &String| !route.trim().is_empty());
        self
    }
}

impl From<LettermintMailer> for MailerConfig {
    fn from(mailer: LettermintMailer) -> Self {
        MailerConfig::custom(DRIVER).settings(mailer).into()
    }
}

/// A variable's trimmed value, or `None` when it is unset or empty.
fn token(env: &Env, key: &str) -> Option<String> {
    env.get::<String>(key)
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

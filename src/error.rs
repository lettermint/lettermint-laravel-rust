use laravel::http::client;

/// A configuration problem, found when the mailer is created or a webhook arrives.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The `lettermint` mail driver needs a project sending token.
    #[error("the Lettermint mailer needs a project token; set `LETTERMINT_PROJECT_TOKEN`")]
    MissingProjectToken,
    /// The webhook endpoint needs the webhook's signing secret.
    #[error(
        "the Lettermint webhook endpoint needs a signing secret; set `LETTERMINT_WEBHOOK_SECRET`"
    )]
    MissingWebhookSecret,
    /// A mailer that uses the `lettermint` driver has settings of another type.
    #[error(
        "mailer `{0}` uses the `lettermint` driver, but its settings aren't `LettermintMailer`"
    )]
    InvalidMailerSettings(String),
    /// The SDK rejected the configuration, such as an invalid base URL.
    #[error(transparent)]
    Sdk(#[from] lettermint::Error),
}

/// Lettermint didn't send an email.
///
/// The transport returns it inside a [`laravel::Error`]. Find it with
/// [`downcast_ref`](laravel::Error::downcast_ref):
///
/// ```
/// use lettermint_laravel::SendError;
///
/// fn describe(error: &laravel::Error) -> Option<String> {
///     let error = error.downcast_ref::<SendError>()?;
///
///     Some(format!("{:?} {:?}", error.lettermint_error().status(), error.lettermint_error().code()))
/// }
/// ```
///
/// When Lettermint answered with an error status, the response is the error's
/// [`source`](std::error::Error::source), as a [`client::Error`]. A queued email then fails without
/// another attempt when the status is a 4xx other than 408, 409 or 429, and retries otherwise.
#[derive(Debug, thiserror::Error)]
#[error("Lettermint didn't send the email: {error}")]
pub struct SendError {
    error: lettermint::Error,
    #[source]
    response: Option<client::Error>,
}

impl SendError {
    pub(crate) fn new(error: lettermint::Error, response: Option<client::Error>) -> Self {
        Self { error, response }
    }

    /// The SDK's error, with the HTTP status, the API's error code and its field errors.
    #[must_use]
    pub fn lettermint_error(&self) -> &lettermint::Error {
        &self.error
    }

    /// Takes the SDK's error.
    #[must_use]
    pub fn into_lettermint_error(self) -> lettermint::Error {
        self.error
    }
}

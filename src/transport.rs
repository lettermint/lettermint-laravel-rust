use std::fmt;
use std::time::Duration;

use laravel::mail::{Address, Email, SentMessage, Transport};
use lettermint::{Attachment, Lettermint, SendOptions};

use crate::http::{LaravelTransport, Recorder};
use crate::{ConfigError, LettermintConfig, LettermintMailer, Options, SendError};

/// The most that all of an email's attachments may hold together.
const ATTACHMENT_LIMIT: usize = 25 * 1024 * 1024;

/// Sends Laravel email through the Lettermint API, with the Lettermint Rust SDK.
///
/// The service provider registers it as the `lettermint` mail driver, so applications rarely
/// create one themselves.
///
/// Each email is sent with its ID as the idempotency key. The ID stays the same across a queued
/// email's retries, so a retry after a timeout doesn't send the email twice.
pub struct LettermintTransport {
    token: String,
    base_url: String,
    timeout: Duration,
    mailer: LettermintMailer,
}

impl LettermintTransport {
    /// A transport for one mailer, without contacting Lettermint.
    ///
    /// # Errors
    ///
    /// Fails when the config has no project token, or the SDK rejects the config.
    pub fn new(config: &LettermintConfig, mailer: LettermintMailer) -> Result<Self, ConfigError> {
        let token = config
            .project_token
            .clone()
            .ok_or(ConfigError::MissingProjectToken)?;
        let transport = Self {
            token,
            base_url: config.base_url.clone(),
            timeout: config.timeout,
            mailer,
        };
        transport.client(Recorder::default())?;

        Ok(transport)
    }

    /// A client whose transport records the response, for this send alone.
    fn client(&self, recorder: Recorder) -> lettermint::Result<Lettermint> {
        Lettermint::builder()
            .sending_token(&self.token)
            .base_url(&self.base_url)
            .timeout(self.timeout)
            .transport(LaravelTransport::recording(recorder))
            .build()
    }
}

impl fmt::Debug for LettermintTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LettermintTransport")
            .field("token", &"[redacted]")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("mailer", &self.mailer)
            .finish()
    }
}

impl Transport for LettermintTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let options = email.option::<Options>()?.unwrap_or_default();
        let recorder = Recorder::default();
        let client = self
            .client(recorder.clone())
            .map_err(|error| laravel::Error::new(500, ConfigError::from(error)))?;

        let mut builder = client
            .emails()
            .compose()
            .from(email.from().to_string())
            .to(addresses(email.to()))
            .cc(addresses(email.cc()))
            .bcc(addresses(email.bcc()))
            .reply_to(addresses(email.reply_to()))
            .subject(email.subject());
        if let Some(html) = email.html() {
            builder = builder.html(html);
        }
        if let Some(text) = email.text() {
            builder = builder.text(text);
        }
        if !email.headers().is_empty() {
            builder = builder.headers(email.headers().iter().cloned());
        }
        if !email.tags().is_empty() {
            builder = builder.tags(email.tags().iter().cloned());
        }
        if let Some(tag) = options.tag {
            builder = builder.tag(tag);
        }
        if !options.metadata.is_empty() {
            builder = builder.metadata(options.metadata);
        }
        if let Some(route) = options.route.or_else(|| self.mailer.route.clone()) {
            builder = builder.route(route);
        }

        let mut remaining = ATTACHMENT_LIMIT;
        for attachment in email.attachments() {
            // Laravel has already read every attachment except URL attachments, which it
            // downloads here.
            let bytes = attachment.bytes().await?;
            remaining = remaining.checked_sub(bytes.len()).ok_or_else(|| {
                laravel::Error::msg("the email's attachments are larger than 25 MiB together")
            })?;
            let mut item = Attachment::from_bytes(attachment.file_name(), &bytes)
                .content_type(attachment.mime_type());
            if let Some(content_id) = attachment.content_id() {
                item = item.content_id(content_id);
            }
            builder = builder.attach(item);
        }

        let key = options
            .idempotency_key
            .unwrap_or_else(|| email.id().to_owned());
        let response = builder
            .send(SendOptions::new().idempotency_key(key))
            .await
            .map_err(|error| {
                laravel::Error::new(500, SendError::new(error, recorder.take_failure()))
            })?;

        Ok(SentMessage::new(response.message_id))
    }
}

fn addresses(addresses: &[Address]) -> Vec<String> {
    addresses.iter().map(ToString::to_string).collect()
}

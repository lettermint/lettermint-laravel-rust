use std::collections::BTreeMap;

use laravel::mail::TransportOption;
use serde::{Deserialize, Serialize};

/// Lettermint options for one email, added with [`Message::with`](laravel::mail::Message::with).
///
/// ```
/// use laravel::mail::Message;
/// use lettermint_laravel::Options;
///
/// let message = Message::new()
///     .subject("Your order has shipped")
///     .text("It's on its way.")
///     .tag("campaign", "shipping")
///     .with(
///         Options::new()
///             .metadata("order_id", "1234")
///             .idempotency_key("order-1234-shipped"),
///     );
/// ```
///
/// The options are stored with the email, so they survive the queue. Other transports ignore
/// them. A message holds one `Options`: adding it again replaces the earlier one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Options {
    /// The idempotency key, in place of the email's ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    /// Metadata that Lettermint stores with the message and includes in webhook payloads. It is
    /// not added to the email's headers.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub metadata: BTreeMap<String, String>,
    /// The single plain tag. Use [`Message::tag`](laravel::mail::Message::tag) for name/value
    /// tags.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The route to send through, in place of the mailer's route.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<String>,
}

impl Options {
    /// No options.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sends this idempotency key, in place of the email's ID.
    #[must_use]
    pub fn idempotency_key(mut self, key: impl Into<String>) -> Self {
        self.idempotency_key = Some(key.into());
        self
    }

    /// Adds a metadata entry, replacing any entry with the same key.
    #[must_use]
    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Sets the single plain tag.
    #[must_use]
    pub fn tag(mut self, tag: impl Into<String>) -> Self {
        self.tag = Some(tag.into());
        self
    }

    /// Sends through this route, in place of the mailer's route.
    #[must_use]
    pub fn route(mut self, route: impl Into<String>) -> Self {
        self.route = Some(route.into());
        self
    }
}

impl TransportOption for Options {
    const NAME: &'static str = "lettermint.options";
}

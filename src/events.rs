//! The events the webhook endpoint dispatches.
//!
//! For each verified delivery, the endpoint dispatches the event for its type, such as
//! [`MessageDelivered`], or [`UnknownWebhookEventReceived`] for a type this version doesn't know.
//! It then dispatches [`WebhookReceived`], which every delivery has, so one listener can see all
//! of them.
//!
//! Each event holds the verified [`WebhookPayload`]. Read its fields from `payload.data`, or
//! decode the data into a type of your own with [`data_as`](WebhookEvent::data_as):
//!
//! ```
//! use laravel::event::Event;
//! use lettermint_laravel::events::{MessageHardBounced, WebhookEvent};
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct Bounce {
//!     message_id: String,
//!     recipient: String,
//! }
//!
//! async fn disable_recipient(event: Event<MessageHardBounced>) -> laravel::Result<()> {
//!     let bounce: Bounce = event.data_as()?;
//!     // ...
//!     # let _ = (bounce.message_id, bounce.recipient);
//!     Ok(())
//! }
//! ```

use lettermint::WebhookPayload;
use lettermint::types::WebhookEvent as EventType;
use serde::de::DeserializeOwned;

/// A typed webhook event, which holds the delivery's verified payload.
pub trait WebhookEvent: Send + Sync + 'static {
    /// The webhook event type, such as `message.delivered`.
    fn event_type() -> EventType
    where
        Self: Sized;

    /// The verified payload.
    fn payload(&self) -> &WebhookPayload;

    /// Decodes the payload's `data` into your own type.
    ///
    /// # Errors
    ///
    /// Fails when the data doesn't match the type.
    fn data_as<T: DeserializeOwned>(&self) -> serde_json::Result<T>
    where
        Self: Sized,
    {
        self.payload().data_as()
    }
}

macro_rules! webhook_events {
    ($($(#[$doc:meta])* $name:ident,)+) => {
        $(
            $(#[$doc])*
            #[derive(Debug, Clone, PartialEq)]
            #[non_exhaustive]
            pub struct $name {
                /// The verified payload.
                pub payload: WebhookPayload,
            }

            impl WebhookEvent for $name {
                fn event_type() -> EventType {
                    EventType::$name
                }

                fn payload(&self) -> &WebhookPayload {
                    &self.payload
                }
            }
        )+

        /// Dispatches the typed event for the payload's type, or reports that the type is unknown.
        pub(crate) async fn dispatch_typed(payload: &WebhookPayload) -> laravel::Result<bool> {
            match &payload.event {
                $(EventType::$name => laravel::event::dispatch($name { payload: payload.clone() }).await?,)+
                _ => return Ok(false),
            }

            Ok(true)
        }
    };
}

webhook_events! {
    /// `message.created`: Lettermint accepted the message for processing.
    MessageCreated,
    /// `message.sent`: the message was sent to the recipient's server.
    MessageSent,
    /// `message.delivered`: the message was delivered.
    MessageDelivered,
    /// `message.hard_bounced`: delivery failed permanently.
    MessageHardBounced,
    /// `message.soft_bounced`: delivery failed temporarily.
    MessageSoftBounced,
    /// `message.spam_complaint`: the recipient reported the message as spam.
    MessageSpamComplaint,
    /// `message.failed`: processing failed.
    MessageFailed,
    /// `message.suppressed`: the message was suppressed.
    MessageSuppressed,
    /// `message.policy_rejected`: the sending policy rejected the message.
    MessagePolicyRejected,
    /// `message.unsubscribed`: the recipient unsubscribed.
    MessageUnsubscribed,
    /// `message.opened`: the recipient opened the email.
    MessageOpened,
    /// `message.clicked`: the recipient clicked a link.
    MessageClicked,
    /// `message.inbound`: an inbound email arrived.
    MessageInbound,
    /// `inbound.rejected`: an inbound email was rejected during SMTP, so no `message.inbound`
    /// follows.
    InboundRejected,
    /// `message.auto_replied`: an automatic reply arrived.
    MessageAutoReplied,
    /// `message.scheduled`: a message was scheduled.
    MessageScheduled,
    /// `message.rescheduled`: a message's schedule changed.
    MessageRescheduled,
    /// `message.canceled`: a scheduled message was canceled.
    MessageCanceled,
    /// `message.released`: a scheduled message was released.
    MessageReleased,
    /// `suppression.added`: a suppression entry was added.
    SuppressionAdded,
    /// `suppression.removed`: a suppression entry was removed.
    SuppressionRemoved,
    /// `webhook.test`: a test event from the dashboard.
    WebhookTest,
}

/// A delivery whose event type this version doesn't know. Update the crate to receive a typed
/// event instead.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct UnknownWebhookEventReceived {
    /// The event type, such as `message.some_new_event`.
    pub event: String,
    /// The verified payload.
    pub payload: WebhookPayload,
}

/// Any verified delivery, dispatched after its typed event.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub struct WebhookReceived {
    /// The verified payload. `payload.event` is the event type.
    pub payload: WebhookPayload,
}

/// Dispatches the events for a verified delivery: its typed event, or
/// [`UnknownWebhookEventReceived`], then [`WebhookReceived`].
///
/// # Errors
///
/// Returns the first listener's error.
pub async fn dispatch(payload: WebhookPayload) -> laravel::Result<()> {
    if !dispatch_typed(&payload).await? {
        laravel::event::dispatch(UnknownWebhookEventReceived {
            event: payload.event.as_str().to_owned(),
            payload: payload.clone(),
        })
        .await?;
    }

    laravel::event::dispatch(WebhookReceived { payload }).await
}

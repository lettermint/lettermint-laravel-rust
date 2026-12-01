//! The webhook endpoint: verifies each delivery with the SDK and dispatches its events.
//!
//! The service provider registers [`handle`] at `POST /{prefix}/webhook`. To register it yourself, for example on another domain, set
//! `LETTERMINT_WEBHOOK_ENABLED=false` and add the route:
//!
//! ```
//! use laravel::routing::Router;
//!
//! fn routes(route: &mut Router) {
//!     route.post("/hooks/lettermint", lettermint_laravel::webhooks::handle);
//! }
//! ```
//!
//! Register it without the `web` middleware group, whose CSRF check rejects webhook requests:
//! use `routing.routes(..)` or `routing.api(..)`, not `routing.web(..)`.

use laravel::axum::Json;
use laravel::axum::body::Bytes;
use laravel::axum::http::{HeaderMap, StatusCode};
use lettermint::{Webhook, WebhookPayload, WebhookVerificationError};
use serde_json::{Value, json};

use crate::{ConfigError, LettermintConfig};

/// Verifies a delivery and dispatches its [events](crate::events).
///
/// Answers `200` with `{"status": "ok"}` once the listeners have run, and `401` with the reason,
/// such as `signature_mismatch`, when the delivery isn't genuine. A listener's error answers
/// `500`, so Lettermint delivers the webhook again later.
///
/// # Errors
///
/// Fails when `LETTERMINT_WEBHOOK_SECRET` isn't set, or a listener fails.
pub async fn handle(headers: HeaderMap, body: Bytes) -> laravel::Result<(StatusCode, Json<Value>)> {
    let payload = match verify(&headers, &body) {
        Ok(payload) => payload,
        Err(Rejected::Config(error)) => return Err(laravel::Error::new(500, error)),
        Err(Rejected::Invalid(error)) => {
            return Ok((
                StatusCode::UNAUTHORIZED,
                Json(json!({ "error": "Invalid signature", "reason": error.reason().as_str() })),
            ));
        }
    };

    crate::events::dispatch(payload).await?;

    Ok((StatusCode::OK, Json(json!({ "status": "ok" }))))
}

/// Verifies a delivery with the configured secret and tolerance, and returns its payload.
///
/// Use it in a handler of your own. Pass the raw body exactly as it arrived.
///
/// # Errors
///
/// Fails when the secret isn't configured, or the delivery isn't genuine.
pub fn verify(headers: &HeaderMap, body: &[u8]) -> Result<WebhookPayload, Rejected> {
    let config = laravel::config();
    let webhooks = &config.section::<LettermintConfig>().webhooks;
    let secret = webhooks
        .secret
        .as_deref()
        .ok_or(ConfigError::MissingWebhookSecret)?;
    let webhook = Webhook::new(secret)
        .map_err(ConfigError::from)?
        .with_tolerance(webhooks.tolerance);

    Ok(webhook.verify(body, headers)?)
}

/// Why [`verify`] rejected a delivery.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Rejected {
    /// The endpoint isn't configured.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// The delivery isn't genuine. Answer `401`.
    #[error(transparent)]
    Invalid(#[from] WebhookVerificationError),
}

//! The official [Lettermint](https://lettermint.co) driver for
//! [Laravel for Rust](https://docs.rs/laravel-rust): send email through Lettermint, use the
//! Lettermint API, and receive verified webhook events.
//!
//! The driver builds on the official [Lettermint Rust SDK](https://docs.rs/lettermint). Its
//! requests go through Laravel's HTTP client, so `laravel::http::client::fake()` fakes them in
//! tests.
//!
//! Add the [service provider](LettermintServiceProvider):
//!
//! ```no_run
//! use std::process::ExitCode;
//!
//! use laravel::Application;
//! use lettermint_laravel::LettermintServiceProvider;
//!
//! fn main() -> ExitCode {
//!     Application::configure()
//!         .with_providers(|providers| {
//!             providers.add(LettermintServiceProvider);
//!         })
//!         .run()
//! }
//! ```
//!
//! Then set `MAIL_MAILER=lettermint` and `LETTERMINT_PROJECT_TOKEN`, and send email as usual:
//!
//! ```no_run
//! use laravel::mail::{self, Message};
//!
//! # async fn example() -> laravel::Result<()> {
//! mail::to("jane@example.com")
//!     .send(Message::new().subject("Welcome to Acme").html("<p>Thanks for signing up.</p>"))
//!     .await?;
//! # Ok(()) }
//! ```
//!
//! The [README](https://github.com/lettermint/lettermint-laravel-rust#readme) is the guide.

mod config;
mod error;
pub mod events;
mod http;
mod options;
mod provider;
mod transport;
pub mod webhooks;

pub use config::{DRIVER, LettermintConfig, LettermintMailer, WebhookConfig};
pub use error::{ConfigError, SendError};
pub use options::Options;
pub use provider::{LettermintServiceProvider, client as build_client, register};
pub use transport::LettermintTransport;

/// The Lettermint SDK, re-exported for its types.
pub use lettermint;

/// The application's Lettermint client, which the service provider registers.
///
/// ```no_run
/// # async fn example() -> laravel::Result<()> {
/// let lettermint = lettermint_laravel::client().await?;
/// let domains = lettermint.domains().list(&Default::default()).await?;
/// # let _ = domains;
/// # Ok(()) }
/// ```
///
/// In a handler, inject it with `Inject<Lettermint>` instead.
///
/// # Errors
///
/// Fails when the service provider isn't registered, or the SDK rejects the config.
pub async fn client() -> laravel::Result<laravel::container::Inject<lettermint::Lettermint>> {
    laravel::container::resolve::<lettermint::Lettermint>().await
}

/// Compiles the README examples as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;

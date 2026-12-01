# Official Lettermint driver for Laravel for Rust

[![Crates.io Version](https://img.shields.io/crates/v/lettermint-laravel?style=flat-square)](https://crates.io/crates/lettermint-laravel)
[![docs.rs](https://img.shields.io/docsrs/lettermint-laravel?style=flat-square)](https://docs.rs/lettermint-laravel)
[![GitHub Tests](https://img.shields.io/github/actions/workflow/status/lettermint/lettermint-laravel-rust/ci.yml?branch=main&label=tests&style=flat-square)](https://github.com/lettermint/lettermint-laravel-rust/actions?query=workflow%3ACI+branch%3Amain)
[![Join our Discord server](https://img.shields.io/discord/1305510095588819035?logo=discord&logoColor=eee&label=Discord&labelColor=464ce5&color=0D0E28&cacheSeconds=43200)](https://lettermint.co/r/discord)

Send email from [Laravel for Rust](https://docs.rs/laravel-rust) through [Lettermint](https://lettermint.co), use the Lettermint API, and receive verified webhook events. The crate builds on the official [Lettermint Rust SDK](https://github.com/lettermint/lettermint-rust), and sends its requests with Laravel's HTTP client.

## Requirements

- Rust 1.99 or later
- Laravel for Rust (`laravel-rust`) 0.1.2 or later

## Installation

```bash
cargo add lettermint-laravel
```

Add the service provider to your application:

```rust,no_run
use std::process::ExitCode;

use laravel::Application;
use lettermint_laravel::LettermintServiceProvider;

fn main() -> ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(LettermintServiceProvider);
        })
        .run()
}
```

The provider reads its configuration from the environment, adds a `lettermint` mailer, registers the Lettermint client, and registers the webhook endpoint.

## Configuration

### Tokens

Lettermint has two kinds of API tokens. Add the ones you need to your `.env` file:

```env
# Sends email: the mail transport and lettermint.emails()
LETTERMINT_PROJECT_TOKEN=lm_...

# The Team API: domains, messages, projects, routes, webhooks, ...
LETTERMINT_TEAM_TOKEN=lm_team_...
```

| Variable | Token | Used by |
| --- | --- | --- |
| `LETTERMINT_PROJECT_TOKEN` | Project sending token, from your project settings | The mail transport and `lettermint.emails()` |
| `LETTERMINT_TEAM_TOKEN` | Team API token | Every other part of the client |

Configure one token or both. Each part uses its own token and never falls back to the other one: with only a project token you can send email, and a Team API call returns an `Error::Config` that names the missing token before any request is made.

### Request timeout

Requests time out after 15 seconds. The timeout covers the whole request, including reading the response. Change it in your `.env` file:

```env
LETTERMINT_TIMEOUT=30
```

### Changing the configuration in code

The configuration is the `LettermintConfig` section. Change it in your application's config callback, which runs after the provider has read the environment:

```rust
use std::time::Duration;

use laravel::Application;
use lettermint_laravel::{LettermintConfig, LettermintServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(LettermintServiceProvider);
    })
    .with_config(|config, _| {
        config.section_mut::<LettermintConfig>().timeout = Duration::from_secs(30);
    });
```

## Sending email

### Set up the mailer

The provider adds a mailer named `lettermint`. Make it the default in your `.env` file:

```env
MAIL_MAILER=lettermint
```

Laravel mail works as usual:

```rust,no_run
use laravel::mail::{self, Message};

# async fn example() -> laravel::Result<()> {
mail::to("jane@example.com")
    .send(Message::new().subject("Welcome to Acme").html("<p>Thanks for signing up.</p>"))
    .await?;
# Ok(()) }
```

Queued email (`queue`, `send_background`) is sent the same way.

### Routes

To send through a specific Lettermint route, set `LETTERMINT_ROUTE_ID`:

```env
LETTERMINT_ROUTE_ID=transactional
```

You can add several mailers with different routes:

```rust
use laravel::Application;
use lettermint_laravel::{LettermintMailer, LettermintServiceProvider};

Application::configure()
    .with_providers(|providers| {
        providers.add(LettermintServiceProvider);
    })
    .with_config(|config, _| {
        config.mail.add_mailer("marketing", LettermintMailer::new().route("marketing"));
        config.mail.add_mailer("transactional", LettermintMailer::new().route("transactional"));
    });
```

```rust,no_run
# use laravel::mail::{self, Message};
# async fn example(newsletter: Message, receipt: Message) -> laravel::Result<()> {
mail::mailer("marketing").to("jane@example.com").send(newsletter).await?;
mail::mailer("transactional").to("jane@example.com").send(receipt).await?;
# Ok(()) }
```

A mailer can also use the driver with `MailerConfig::custom("lettermint")`. It then sends through the project's default route.

### Idempotency

An idempotency key makes retries safe: Lettermint processes a key once, so a retried request does not send the email twice.

The transport sends the email's ID as its idempotency key. Laravel gives each email an ID that stays the same across a queued email's retries, so a retry after a timeout never sends the email twice, and two different emails never share a key.

To send a key of your own, add it with `Options`:

```rust
use laravel::mail::Message;
use lettermint_laravel::Options;

# let order_id = 1234;
let message = Message::new()
    .subject("Your order has shipped")
    .text("It's on its way.")
    .with(Options::new().idempotency_key(format!("order-{order_id}-shipped")));
```

### Tags and metadata

Name/value tags use Laravel's `tag` method. Metadata, the single plain tag and a per-email route use `Options`:

```rust
use laravel::mail::Message;
use lettermint_laravel::Options;

let message = Message::new()
    .subject("Your order has shipped")
    .text("It's on its way.")
    .tag("campaign", "shipping")
    .tag("environment", "production")
    .with(
        Options::new()
            .metadata("order_id", "1234")
            .metadata("tracking_number", "1Z999")
            .tag("transactional")
            .route("transactional"),
    );
```

Tag names have 1 to 32 characters and values 1 to 64 characters, both from `A-Z`, `a-z`, `0-9`, `_` and `-`. Names are case-sensitive, must be unique and must not start with `__lettermint`. An email can have up to 20 name/value tags, or 19 when it also has a plain tag. The SDK checks these rules before the request is sent.

Metadata is stored with the message and included in webhook payloads; it is not added to the email's headers. A message holds one `Options`: adding it again replaces the earlier one. Other transports ignore it.

### Headers and attachments

Custom headers (`Message::header`), attachments (`Message::attach`) and inline images (`Message::embed`, referenced with `cid:`) are sent as they are. URL attachments are downloaded before the email is sent. All of an email's attachments together may hold up to 25 MiB.

### Errors

When Lettermint rejects an email or cannot be reached, the send returns a `laravel::Error` that holds a `SendError`. `SendError::lettermint_error()` returns the SDK's error, with the HTTP status, the API's error code and its field errors:

```rust
use lettermint_laravel::{SendError, lettermint};

fn describe(error: &laravel::Error) {
    let Some(error) = error.downcast_ref::<SendError>() else {
        return;
    };

    match error.lettermint_error() {
        lettermint::Error::Validation(error) => eprintln!("{:?}", error.errors()),
        lettermint::Error::RateLimit(error) => eprintln!("retry after {:?}", error.retry_after()),
        other => eprintln!("{other}"),
    }
}
```

A queued email that Lettermint rejects with a 4xx status other than 408, 409 or 429 fails without another attempt, because sending it again can't change the outcome. Rate limits, server errors, timeouts and connection failures are retried.

See the [Rust SDK README](https://github.com/lettermint/lettermint-rust#errors) for every error variant.

## Using the Lettermint client

The provider registers one `lettermint::Lettermint` client as a singleton, built from your configuration. It holds no message state, so the same instance serves every request and queue worker. Resolve it with `lettermint_laravel::client()`, or inject it in a handler:

```rust,no_run
use laravel::container::Inject;
use lettermint_laravel::lettermint::{Lettermint, SendOptions};

async fn send_invoice(lettermint: Inject<Lettermint>) -> laravel::Result<String> {
    let response = lettermint
        .emails()
        .compose()
        .from("billing@acme.com")
        .to("jane@example.com")
        .subject("Your invoice")
        .html("<p>Your invoice is attached.</p>")
        .send(SendOptions::new().idempotency_key("invoice-1234"))
        .await?;

    Ok(response.message_id)
}
```

### Team API

With `LETTERMINT_TEAM_TOKEN` configured:

```rust,no_run
use lettermint_laravel::lettermint::types::{DomainStatus, ListDomainsQuery};

# async fn example() -> laravel::Result<()> {
let lettermint = lettermint_laravel::client().await?;

let domains = lettermint
    .domains()
    .list(&ListDomainsQuery { filter_status: Some(DomainStatus::Verified), ..Default::default() })
    .await?;

let team = lettermint.team().retrieve(&Default::default()).await?;
# let _ = (domains, team);
# Ok(()) }
```

The [Rust SDK README](https://github.com/lettermint/lettermint-rust) documents every part of the client, the email builder, batch sending, scheduling, pagination and the response types. The crate re-exports the SDK as `lettermint_laravel::lettermint`.

### Laravel's HTTP client

The client sends its requests with Laravel's HTTP client, with redirects and transport retries turned off. Its hooks and tracing see every request, and `laravel::http::client::fake()` fakes them in tests.

## Webhooks

The provider receives Lettermint webhooks, verifies their signature with the Rust SDK, and dispatches a Laravel event for each delivery.

### Configuration

Add the webhook's signing secret, including its `whsec_` prefix, to your `.env` file:

```env
LETTERMINT_WEBHOOK_SECRET=whsec_...
```

Optionally change the route prefix and the timestamp tolerance (in seconds):

```env
LETTERMINT_WEBHOOK_PREFIX=lettermint
LETTERMINT_WEBHOOK_TOLERANCE=300
```

### Webhook endpoint

The provider registers this endpoint, without a middleware group:

```text
POST /{prefix}/webhook
```

By default this is `POST /lettermint/webhook`. Add its URL to the webhook in your Lettermint dashboard.

Every request must carry the `X-Lettermint-Signature` and `X-Lettermint-Delivery` headers that Lettermint sends, and the raw body exactly as it was sent. If a proxy sits in front of your application, make sure it forwards both headers and does not change the body. A request that fails verification gets a `401` response whose `reason` says why, for example `signature_mismatch` or `timestamp_out_of_tolerance`, and no event is dispatched.

### Custom webhook routes

To register the endpoint yourself, disable the automatic route:

```env
LETTERMINT_WEBHOOK_ENABLED=false
```

Then register the handler:

```rust
use laravel::Application;
use lettermint_laravel::LettermintServiceProvider;

Application::configure()
    .with_providers(|providers| {
        providers.add(LettermintServiceProvider);
    })
    .with_routing(|routing, _| {
        routing.routes(|route| {
            route.post("/hooks/lettermint", lettermint_laravel::webhooks::handle);
        });
    });
```

Register it with `routing.routes(..)` or `routing.api(..)`, not `routing.web(..)`: the `web` group's CSRF check rejects webhook requests.

In a handler of your own, `lettermint_laravel::webhooks::verify(&headers, &body)` returns the verified `WebhookPayload`, and `lettermint_laravel::events::dispatch(payload)` dispatches its events.

### Handling webhook events

Listen to the events you need:

```rust
use laravel::Application;
use laravel::event::Event;
use lettermint_laravel::events::{MessageDelivered, MessageHardBounced, WebhookEvent};
use serde::Deserialize;

#[derive(Deserialize)]
struct Bounce {
    message_id: String,
    recipient: String,
}

async fn log_delivery(event: Event<MessageDelivered>) {
    tracing::info!(message_id = %event.payload.data["message_id"], "Email delivered");
}

async fn disable_recipient(event: Event<MessageHardBounced>) -> laravel::Result<()> {
    // A permanent bounce: consider disabling the recipient.
    let bounce: Bounce = event.data_as()?;
    tracing::warn!(message_id = %bounce.message_id, recipient = %bounce.recipient, "Hard bounce");
    Ok(())
}

Application::configure().with_events(|events, _| {
    events.listen(log_delivery);
    events.listen(disable_recipient);
});
```

Listeners in your `app` crate marked `#[listener]` are discovered automatically. The endpoint answers `200` once every listener has run. When a listener returns an error, the endpoint answers `500`, and Lettermint delivers the webhook again later.

### Available events

All event types are in `lettermint_laravel::events`.

| Event type | Webhook type | Description |
| --- | --- | --- |
| `MessageCreated` | `message.created` | Message accepted for processing |
| `MessageSent` | `message.sent` | Message sent to the recipient's server |
| `MessageDelivered` | `message.delivered` | Message delivered |
| `MessageHardBounced` | `message.hard_bounced` | Permanent delivery failure |
| `MessageSoftBounced` | `message.soft_bounced` | Temporary delivery failure |
| `MessageSpamComplaint` | `message.spam_complaint` | Recipient reported spam |
| `MessageFailed` | `message.failed` | Processing failure |
| `MessageSuppressed` | `message.suppressed` | Message suppressed |
| `MessagePolicyRejected` | `message.policy_rejected` | Rejected by the sending policy |
| `MessageUnsubscribed` | `message.unsubscribed` | Recipient unsubscribed |
| `MessageOpened` | `message.opened` | Recipient opened the email |
| `MessageClicked` | `message.clicked` | Recipient clicked a link |
| `MessageInbound` | `message.inbound` | Inbound email received |
| `InboundRejected` | `inbound.rejected` | Inbound email permanently rejected during SMTP, so no `message.inbound` follows |
| `MessageAutoReplied` | `message.auto_replied` | An automatic reply was received |
| `MessageScheduled` | `message.scheduled` | A message was scheduled |
| `MessageRescheduled` | `message.rescheduled` | A message's schedule changed |
| `MessageCanceled` | `message.canceled` | A scheduled message was canceled |
| `MessageReleased` | `message.released` | A scheduled message was released |
| `SuppressionAdded` | `suppression.added` | Suppression entry added |
| `SuppressionRemoved` | `suppression.removed` | Suppression entry removed |
| `WebhookTest` | `webhook.test` | Test event from the dashboard |

### Event structure

Each typed event has one field, `payload`, the verified `lettermint::WebhookPayload`:

```rust
# use lettermint_laravel::events::MessageDelivered;
# fn example(event: &MessageDelivered) {
let id: Option<&str> = event.payload.id.as_deref();               // The delivery ID
let kind: &str = event.payload.event.as_str();                     // "message.delivered"
let timestamp: Option<&str> = event.payload.timestamp.as_deref(); // ISO 8601
let data: &serde_json::Value = &event.payload.data;                // data["message_id"], data["recipient"], ...
let context: &serde_json::Value = &event.payload.extra["context"]; // The payload's other fields
# let _ = (id, kind, timestamp, data, context);
# }
```

The `WebhookEvent` trait gives every typed event `data_as::<T>()`, which decodes `data` into a type of your own, and `event_type()`.

### Unknown event types

When Lettermint sends an event type that your version of the crate does not know yet, the delivery is still acknowledged with a `200` response, and an `UnknownWebhookEventReceived` event is dispatched with the event name and the verified payload. Update the crate to receive a typed event instead.

### Listening to all events

After its typed event (or `UnknownWebhookEventReceived`), every delivery also dispatches `WebhookReceived`, so one listener receives all of them:

```rust
use laravel::event::Event;
use lettermint_laravel::events::WebhookReceived;

async fn log_webhook(event: Event<WebhookReceived>) {
    tracing::info!(r#type = event.payload.event.as_str(), id = ?event.payload.id, "Webhook received");
}
```

## Testing your application

Lettermint requests go through Laravel's HTTP client, so fake them like any other request:

```rust,ignore
use laravel::http::client;
use laravel::mail::{self, Message};
use serde_json::json;

#[laravel::test(app = application)]
async fn sends_the_welcome_email() {
    let http = client::fake()
        .prevent_stray_requests()
        .with("https://api.lettermint.co/v1/send", json!({ "message_id": "msg_123", "status": "pending" }));

    mail::to("jane@example.com").send(Message::new().subject("Welcome").text("Hi")).await.unwrap();

    http.assert_sent(|request| request.json::<serde_json::Value>().unwrap()["subject"] == "Welcome");
}
```

Use `laravel::mail::fake()` when the test doesn't need to see the request at all.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Security Vulnerabilities

Please review [our security policy](../../security/policy) on how to report security vulnerabilities.

## Credits

- [Bjarn Bronsveld](https://github.com/bjarn)
- [All Contributors](../../contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.

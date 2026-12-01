//! The webhook endpoint and its events.

mod common;

use common::{SECRET, app, mail_app, sign};
use laravel::event::{self, Event};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use lettermint_laravel::events::{
    MessageDelivered, MessageHardBounced, UnknownWebhookEventReceived, WebhookEvent,
    WebhookReceived,
};
use serde::Deserialize;
use serde_json::json;

const DELIVERED: &str = r#"{"id":"evt_1","event":"message.delivered","timestamp":"2026-12-01T10:00:00Z","data":{"message_id":"msg_123","recipient":"jane@example.com","response":{"status_code":250}},"context":{"scope":"project"}}"#;

async fn deliver(app: &Application, path: &str, body: &str) -> TestResponse {
    let (signature, delivery) = sign(SECRET, body);

    app.post(path)
        .header("X-Lettermint-Signature", signature)
        .header("X-Lettermint-Delivery", delivery)
        .header("Content-Type", "application/json")
        .body(body.to_owned())
        .await
}

#[laravel::test(app = mail_app)]
async fn dispatches_the_typed_event_and_webhook_received(app: Application) {
    let events = event::fake();

    deliver(&app, "/lettermint/webhook", DELIVERED)
        .await
        .assert_status(200)
        .assert_exact_json(json!({ "status": "ok" }));

    events
        .assert_dispatched_times::<MessageDelivered>(1)
        .assert_dispatched_where::<MessageDelivered>(|event| {
            event.payload.id.as_deref() == Some("evt_1")
                && event.payload.data["recipient"] == "jane@example.com"
                && event.payload.extra["context"]["scope"] == "project"
        })
        .assert_dispatched_where::<WebhookReceived>(|event| {
            event.payload.event.as_str() == "message.delivered"
        })
        .assert_not_dispatched::<UnknownWebhookEventReceived>();
}

#[laravel::test(app = mail_app)]
async fn decodes_the_data_into_a_type_of_your_own(app: Application) {
    #[derive(Deserialize)]
    struct Delivered {
        message_id: String,
        recipient: String,
    }

    let events = event::fake();
    deliver(&app, "/lettermint/webhook", DELIVERED)
        .await
        .assert_status(200);

    let event = events.dispatched::<MessageDelivered>().remove(0);
    let data: Delivered = event.data_as().unwrap();
    assert_eq!(
        (data.message_id.as_str(), data.recipient.as_str()),
        ("msg_123", "jane@example.com")
    );
    assert_eq!(MessageDelivered::event_type().as_str(), "message.delivered");
}

#[laravel::test(app = mail_app)]
async fn acknowledges_an_unknown_event_type(app: Application) {
    let events = event::fake();
    let body = r#"{"id":"evt_2","event":"message.some_new_event","data":{}}"#;

    deliver(&app, "/lettermint/webhook", body)
        .await
        .assert_status(200);

    events
        .assert_dispatched_where::<UnknownWebhookEventReceived>(|event| {
            event.event == "message.some_new_event"
        })
        .assert_dispatched_times::<WebhookReceived>(1)
        .assert_not_dispatched::<MessageDelivered>();
}

#[laravel::test(app = mail_app)]
async fn rejects_a_delivery_with_a_wrong_signature(app: Application) {
    let events = event::fake();
    let (signature, delivery) = sign("whsec_wrong", DELIVERED);

    app.post("/lettermint/webhook")
        .header("X-Lettermint-Signature", signature)
        .header("X-Lettermint-Delivery", delivery)
        .body(DELIVERED)
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "error": "Invalid signature", "reason": "signature_mismatch" }));

    events.assert_nothing_dispatched();
}

#[laravel::test(app = mail_app)]
async fn rejects_a_delivery_without_headers(app: Application) {
    let events = event::fake();

    app.post("/lettermint/webhook")
        .body(DELIVERED)
        .await
        .assert_status(401)
        .assert_json_path("reason", "signature_header_missing");

    events.assert_nothing_dispatched();
}

async fn fail(_: Event<MessageHardBounced>) -> laravel::Result<()> {
    Err(laravel::Error::msg("the database is down"))
}

fn failing_listener_app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .replace_env(laravel::config::Env::from_iter([(
            "LETTERMINT_WEBHOOK_SECRET",
            SECRET,
        )]))
        .with_providers(|providers| {
            providers.add(lettermint_laravel::LettermintServiceProvider);
        })
        .with_events(|events, _| {
            events.listen(fail);
        })
        .create()
}

#[laravel::test(app = failing_listener_app)]
async fn a_failing_listener_answers_500_so_lettermint_retries(app: Application) {
    let body = r#"{"id":"evt_3","event":"message.hard_bounced","data":{"message_id":"msg_1"}}"#;

    deliver(&app, "/lettermint/webhook", body)
        .await
        .assert_status(500);
}

#[laravel::test]
async fn fails_without_a_signing_secret() {
    let app = app(&[]);

    app.scope(async || {
        let events = event::fake();
        deliver(&app, "/lettermint/webhook", DELIVERED)
            .await
            .assert_status(500);
        events.assert_nothing_dispatched();
    })
    .await;
}

#[laravel::test]
async fn uses_the_configured_prefix() {
    let app = app(&[
        ("LETTERMINT_WEBHOOK_SECRET", SECRET),
        ("LETTERMINT_WEBHOOK_PREFIX", "/hooks/"),
    ]);

    app.scope(async || {
        let _events = event::fake();
        deliver(&app, "/hooks/webhook", DELIVERED)
            .await
            .assert_status(200);
        deliver(&app, "/lettermint/webhook", DELIVERED)
            .await
            .assert_status(404);
    })
    .await;
}

#[laravel::test]
async fn registers_no_route_when_disabled() {
    let app = app(&[
        ("LETTERMINT_WEBHOOK_SECRET", SECRET),
        ("LETTERMINT_WEBHOOK_ENABLED", "false"),
    ]);

    app.scope(async || {
        deliver(&app, "/lettermint/webhook", DELIVERED)
            .await
            .assert_status(404);
    })
    .await;
}

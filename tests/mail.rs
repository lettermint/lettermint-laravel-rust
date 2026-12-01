//! The `lettermint` mail driver, against a faked Lettermint API.

mod common;

use common::{PROJECT_TOKEN, SEND_URL, TEAM_TOKEN, app, mail_app};
use laravel::Application;
use laravel::config::mail::MailerConfig;
use laravel::http::client::{self, Request};
use laravel::mail::{self, Address, Attachment, Message};
use lettermint_laravel::{ConfigError, LettermintMailer, Options, SendError};
use serde_json::{Value, json};

fn accepted() -> client::FakeResponse {
    client::response().json(json!({ "message_id": "msg_123", "status": "pending" }))
}

fn body(request: &Request) -> Value {
    request.json().unwrap()
}

#[laravel::test(app = mail_app)]
async fn sends_an_email_through_the_lettermint_api() {
    let http = client::fake()
        .prevent_stray_requests()
        .with(SEND_URL, accepted());

    let sent = mail::to("jane@example.com")
        .send(
            Message::new()
                .subject("Welcome to Acme")
                .html("<p>Thanks for signing up.</p>")
                .text("Thanks for signing up."),
        )
        .await
        .unwrap();

    assert_eq!(sent.id(), Some("msg_123"));
    http.assert_sent_count(1).assert_sent(|request| {
        let body = body(request);
        request.method() == "POST"
            && request.header("x-lettermint-token") == Some(PROJECT_TOKEN)
            && request.header("authorization").is_none()
            && body["from"] == "Acme <hello@acme.test>"
            && body["to"] == json!(["jane@example.com"])
            && body["subject"] == "Welcome to Acme"
            && body["html"] == "<p>Thanks for signing up.</p>"
            && body["text"] == "Thanks for signing up."
            && body.get("route").is_none()
    });
}

#[laravel::test(app = mail_app)]
async fn sends_the_emails_id_as_the_idempotency_key() {
    let http = client::fake()
        .prevent_stray_requests()
        .with(SEND_URL, accepted());

    mail::to("jane@example.com")
        .send(Message::new().subject("Hi").text("Hello"))
        .await
        .unwrap();
    mail::to("jane@example.com")
        .send(Message::new().subject("Hi").text("Hello"))
        .await
        .unwrap();

    let keys: Vec<String> = http
        .sent()
        .iter()
        .map(|request| request.header("idempotency-key").unwrap().to_owned())
        .collect();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys[0], "");
    assert_ne!(keys[0], keys[1], "each email has its own key");
}

#[laravel::test(app = mail_app)]
async fn sends_every_supported_field() {
    let http = client::fake()
        .prevent_stray_requests()
        .with(SEND_URL, accepted());

    mail::to(vec![
        Address::new("jane@example.com"),
        Address::new("john@example.com").with_name("John"),
    ])
    .cc("cc@example.com")
    .bcc("bcc@example.com")
    .send(
        Message::new()
            .from(("billing@acme.test", "Acme Billing"))
            .reply_to("support@acme.test")
            .subject("Your invoice")
            .html(r#"<img src="cid:logo"> Your invoice is attached."#)
            .header("List-Unsubscribe", "<https://acme.test/unsubscribe>")
            .tag("campaign", "invoices")
            .tag("customer", "new")
            .attach(Attachment::from_bytes(b"%PDF-1.4".to_vec(), "invoice.pdf"))
            .embed("logo", Attachment::from_bytes(b"png".to_vec(), "logo.png"))
            .with(
                Options::new()
                    .metadata("invoice_id", "42")
                    .tag("billing")
                    .route("billing")
                    .idempotency_key("invoice-42"),
            ),
    )
    .await
    .unwrap();

    http.assert_sent_count(1).assert_sent(|request| {
        let body = body(request);
        request.header("idempotency-key") == Some("invoice-42")
            && body["from"] == "Acme Billing <billing@acme.test>"
            && body["to"] == json!(["jane@example.com", "John <john@example.com>"])
            && body["cc"] == json!(["cc@example.com"])
            && body["bcc"] == json!(["bcc@example.com"])
            && body["reply_to"] == json!(["support@acme.test"])
            && body["headers"] == json!({ "List-Unsubscribe": "<https://acme.test/unsubscribe>" })
            && body["tags"]
                == json!([
                    { "name": "campaign", "value": "invoices" },
                    { "name": "customer", "value": "new" },
                ])
            && body["tag"] == "billing"
            && body["metadata"] == json!({ "invoice_id": "42" })
            && body["route"] == "billing"
            && body["attachments"]
                == json!([
                    { "filename": "invoice.pdf", "content": "JVBERi0xLjQ=", "content_type": "application/pdf" },
                    { "filename": "logo.png", "content": "cG5n", "content_type": "image/png", "content_id": "logo" },
                ])
    });
}

#[laravel::test]
async fn sends_through_the_route_of_the_mailer() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .replace_env(laravel::config::Env::from_iter([
            ("LETTERMINT_PROJECT_TOKEN", PROJECT_TOKEN),
            ("LETTERMINT_ROUTE_ID", "default-route"),
        ]))
        .with_providers(|providers| {
            providers.add(lettermint_laravel::LettermintServiceProvider);
        })
        .with_config(|config, _| {
            config.mail.from = "hello@acme.test".into();
            config
                .mail
                .add_mailer("marketing", LettermintMailer::new().route("marketing"));
            config
                .mail
                .add_mailer("bare", MailerConfig::custom("lettermint"));
        })
        .create();

    app.scope(async || {
        let http = client::fake()
            .prevent_stray_requests()
            .with(SEND_URL, accepted());
        for mailer in ["lettermint", "marketing", "bare"] {
            mail::mailer(mailer)
                .to("jane@example.com")
                .send(Message::new().subject("Hi").text("Hello"))
                .await
                .unwrap();
        }

        let routes: Vec<Value> = http
            .sent()
            .iter()
            .map(|request| body(request)["route"].clone())
            .collect();
        assert_eq!(
            routes,
            [json!("default-route"), json!("marketing"), Value::Null]
        );
    })
    .await;
}

#[laravel::test(app = mail_app)]
async fn a_rejected_email_fails_for_good() {
    let http = client::fake().prevent_stray_requests().with(
        SEND_URL,
        client::response()
            .status(422)
            .json(json!({ "message": "The to field is invalid.", "errors": { "to": ["The to field is invalid."] } })),
    );

    let error = mail::to("jane@example.com")
        .send(Message::new().subject("Hi").text("Hello"))
        .await
        .unwrap_err();

    let send_error = find::<SendError>(&error).expect("a SendError");
    assert!(matches!(
        send_error.lettermint_error(),
        lettermint::Error::Validation(_)
    ));
    assert!(
        error.to_string().contains("The to field is invalid."),
        "{error}"
    );
    assert!(
        http_error(&error).is_some_and(client::Error::is_permanent),
        "a 422 must not be retried"
    );
    http.assert_sent_count(1);
}

#[laravel::test(app = mail_app)]
async fn a_rate_limited_email_can_be_retried() {
    let _http = client::fake().prevent_stray_requests().with(
        SEND_URL,
        client::response()
            .status(429)
            .header("Retry-After", "5")
            .json(json!({ "message": "Too Many Attempts." })),
    );

    let error = mail::to("jane@example.com")
        .send(Message::new().subject("Hi").text("Hello"))
        .await
        .unwrap_err();

    assert!(matches!(
        find::<SendError>(&error).unwrap().lettermint_error(),
        lettermint::Error::RateLimit(_)
    ));
    assert!(http_error(&error).is_some_and(|error| !error.is_permanent()));
}

#[laravel::test(app = mail_app)]
async fn a_connection_failure_can_be_retried() {
    let _http = client::fake()
        .prevent_stray_requests()
        .with(SEND_URL, client::failed_connection());

    let error = mail::to("jane@example.com")
        .send(Message::new().subject("Hi").text("Hello"))
        .await
        .unwrap_err();

    assert!(matches!(
        find::<SendError>(&error).unwrap().lettermint_error(),
        lettermint::Error::Connection { .. }
    ));
    assert!(http_error(&error).is_none());
}

#[laravel::test]
async fn refuses_to_send_without_a_project_token() {
    let app = app(&[
        ("MAIL_MAILER", "lettermint"),
        ("LETTERMINT_TEAM_TOKEN", TEAM_TOKEN),
    ]);

    app.scope(async || {
        let http = client::fake().prevent_stray_requests();

        let error = mail::to("jane@example.com")
            .send(Message::new().subject("Hi").text("Hello"))
            .await
            .unwrap_err();

        assert!(matches!(
            find::<ConfigError>(&error),
            Some(ConfigError::MissingProjectToken)
        ));
        http.assert_nothing_sent();
    })
    .await;
}

#[laravel::test]
async fn does_not_change_the_default_mailer() {
    let app = app(&[("LETTERMINT_PROJECT_TOKEN", PROJECT_TOKEN)]);

    app.scope(async || {
        assert_eq!(laravel::config().mail.default, "log");
        assert!(laravel::config().mail.mailers.contains_key("lettermint"));
    })
    .await;
}

#[laravel::test(app = mail_app)]
async fn the_client_uses_laravels_http_client_and_both_tokens() {
    let http = client::fake().prevent_stray_requests().with(
        "https://api.lettermint.co/v1/ping",
        client::response().json(json!({ "message": "pong" })),
    );

    let lettermint = lettermint_laravel::client().await.unwrap();
    lettermint.ping().await.unwrap();

    http.assert_sent_count(1).assert_sent(|request| {
        request.header("authorization") == Some(&format!("Bearer {TEAM_TOKEN}"))
    });
}

fn find<E: std::error::Error + 'static>(error: &laravel::Error) -> Option<&E> {
    error.chain().find_map(|source| source.downcast_ref::<E>())
}

fn http_error(error: &laravel::Error) -> Option<&client::Error> {
    find::<client::Error>(error)
}

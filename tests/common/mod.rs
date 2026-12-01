#![allow(dead_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, KeyInit, Mac};
use laravel::Application;
use laravel::config::Env;
use laravel::mail::Address;
use lettermint_laravel::LettermintServiceProvider;
use sha2::Sha256;

pub const PROJECT_TOKEN: &str = "lm_projecttoken";
pub const TEAM_TOKEN: &str = "lm_team_teamtoken";
pub const SECRET: &str = "whsec_testsecret";
pub const SEND_URL: &str = "https://api.lettermint.co/v1/send";

/// An application with the Lettermint provider, the environment `vars` and `hello@acme.test` as
/// the default sender.
pub fn app(vars: &[(&str, &str)]) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .replace_env(Env::from_iter(vars.iter().copied()))
        .with_providers(|providers| {
            providers.add(LettermintServiceProvider);
        })
        .with_config(|config, _| {
            config.mail.from = Address::new("hello@acme.test").with_name("Acme");
        })
        .create()
}

/// An application that sends email through the `lettermint` mailer.
pub fn mail_app() -> Application {
    app(&[
        ("MAIL_MAILER", "lettermint"),
        ("LETTERMINT_PROJECT_TOKEN", PROJECT_TOKEN),
        ("LETTERMINT_TEAM_TOKEN", TEAM_TOKEN),
        ("LETTERMINT_WEBHOOK_SECRET", SECRET),
    ])
}

/// The `X-Lettermint-Signature` and `X-Lettermint-Delivery` values for `body`, signed now.
pub fn sign(secret: &str, body: &str) -> (String, String) {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string();
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body.as_bytes());

    (
        format!(
            "t={timestamp},v1={}",
            hex::encode(mac.finalize().into_bytes())
        ),
        timestamp,
    )
}

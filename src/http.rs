//! The SDK's HTTP transport, built on Laravel's HTTP client.

use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use async_trait::async_trait;
use laravel::http::client::{self, Client, reqwest};
use lettermint::{HttpRequest, HttpResponse};

/// Follows no redirects, so tokens only reach Lettermint, and never retries, so a queued
/// delivery's tries are the only ones.
static CLIENT: LazyLock<Client> = LazyLock::new(|| {
    Client::new().configure_transport(|transport| {
        transport
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
    })
});

/// Sends the SDK's requests with Laravel's HTTP client, so `client::fake()`, the client's hooks
/// and its tracing see them.
///
/// A recording transport keeps the last response, so the mail transport can hand a rejection to
/// the queue as an HTTP error.
#[derive(Debug, Clone, Default)]
pub(crate) struct LaravelTransport {
    last: Option<Recorder>,
}

impl LaravelTransport {
    pub(crate) fn recording(recorder: Recorder) -> Self {
        Self {
            last: Some(recorder),
        }
    }
}

#[async_trait]
impl lettermint::Transport for LaravelTransport {
    async fn send(&self, request: HttpRequest) -> lettermint::Result<HttpResponse> {
        let timeout = request.timeout;
        let mut pending = CLIENT.request(request.method, request.url).timeout(timeout);
        let mut content_type = None;
        for (name, value) in &request.headers {
            let value = value.to_str().map_err(|_| {
                lettermint::Error::connection(format!("the `{name}` header's value isn't valid"))
            })?;
            if name == reqwest::header::CONTENT_TYPE {
                content_type = Some(value.to_owned());
            } else {
                pending = pending.header(name.as_str(), value);
            }
        }
        if let Some(body) = request.body {
            pending = pending.body(body, content_type.as_deref().unwrap_or("application/json"));
        }

        let response = pending.send().await.map_err(|error| {
            if error.is_timeout() {
                lettermint::Error::timeout(timeout)
            } else {
                lettermint::Error::connection(error)
            }
        })?;
        let http = HttpResponse::new(
            response.status().as_u16(),
            response.headers().clone(),
            response.bytes().to_vec(),
        );
        if let Some(recorder) = &self.last {
            recorder.set(response);
        }

        Ok(http)
    }
}

/// The last response a recording transport received.
#[derive(Debug, Clone, Default)]
pub(crate) struct Recorder(Arc<Mutex<Option<client::Response>>>);

impl Recorder {
    fn set(&self, response: client::Response) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(response);
    }

    /// The last response, as an HTTP client error when its status isn't `2xx`.
    pub(crate) fn take_failure(&self) -> Option<client::Error> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .filter(client::Response::failed)
            .map(|response| client::Error::Status(Box::new(response)))
    }
}

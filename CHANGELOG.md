# Changelog

All notable changes to `lettermint-laravel` will be documented in this file.

## Unreleased

- The `lettermint` mail driver and mailer, built on the Lettermint Rust SDK, with routes, tags, metadata, attachments and idempotency keys.
- The Lettermint client as a singleton, sending its requests with Laravel's HTTP client.
- The webhook endpoint, with signature verification and an event for each webhook type.

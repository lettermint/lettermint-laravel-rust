# Changelog

All notable changes to `lettermint-laravel` will be documented in this file.

## v0.1.0 - 2026-12-01

### What's Changed

* ci: Bump actions-rust-lang/setup-rust-toolchain from 1.17.0 to 2.0.1 by @dependabot[bot] in https://github.com/lettermint/lettermint-laravel-rust/pull/1
* ci: Bump stefanzweifel/changelog-updater-action from 1.12.0 to 1.13.3 by @dependabot[bot] in https://github.com/lettermint/lettermint-laravel-rust/pull/2
* ci: Bump actions/create-github-app-token from 2.2.2 to 3.4.0 by @dependabot[bot] in https://github.com/lettermint/lettermint-laravel-rust/pull/3
* ci: skip the upload when the release version is already on crates.io by @bjarn in https://github.com/lettermint/lettermint-laravel-rust/pull/4

### New Contributors

* @dependabot[bot] made their first contribution in https://github.com/lettermint/lettermint-laravel-rust/pull/1
* @bjarn made their first contribution in https://github.com/lettermint/lettermint-laravel-rust/pull/4

**Full Changelog**: https://github.com/lettermint/lettermint-laravel-rust/commits/v0.1.0

## Unreleased

- The `lettermint` mail driver and mailer, built on the Lettermint Rust SDK, with routes, tags, metadata, attachments and idempotency keys.
- The Lettermint client as a singleton, sending its requests with Laravel's HTTP client.
- The webhook endpoint, with signature verification and an event for each webhook type.

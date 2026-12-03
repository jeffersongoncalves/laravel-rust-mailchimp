![Laravel Rust Mailchimp](banners/laravel-rust-mailchimp.png)

# Laravel Rust Mailchimp

[![Release](https://img.shields.io/github/v/release/jeffersongoncalves/laravel-rust-mailchimp?style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-mailchimp/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/jeffersongoncalves/laravel-rust-mailchimp/tests.yml?branch=main&label=tests&style=flat-square)](https://github.com/jeffersongoncalves/laravel-rust-mailchimp/actions/workflows/tests.yml)
[![License](https://img.shields.io/github/license/jeffersongoncalves/laravel-rust-mailchimp?style=flat-square)](LICENSE.md)

Mailchimp Marketing API v3 client for [Laravel for Rust](https://laravel.com/rust): audiences (lists), members, campaigns, reports and automations. The datacenter is taken from the API key suffix. Built on the framework's HTTP client — `laravel::http::client::fake()` works in your tests.

Rust port of [jeffersongoncalves/laravel-mailchimp](https://github.com/jeffersongoncalves/laravel-mailchimp).

> Laravel for Rust is in beta (0.x). This crate follows it and may break with it until 1.0.

## Installation

```toml
[dependencies]
laravel-rust-mailchimp = { git = "https://github.com/jeffersongoncalves/laravel-rust-mailchimp" }
```

```rust
Application::configure()
    .with_providers(|providers| {
        providers.add(laravel_rust_mailchimp::MailchimpServiceProvider);
    })
```

## Configuration

| Env | Default | Meaning |
|---|---|---|
| `MAILCHIMP_API_KEY` | — | e.g. `abc123-us21`; `us21` is the datacenter |
| `MAILCHIMP_BASE_URL` | — | Overrides `https://<dc>.api.mailchimp.com/3.0` |

## Usage

```rust
use laravel::container::Inject;
use laravel_rust_mailchimp::{Mailchimp, MailchimpError, Member};
use serde_json::json;

async fn example(mc: Inject<Mailchimp>) -> Result<(), MailchimpError> {
    mc.lists().list(Some(10), None).await?;

    let ada = Member { first_name: Some("Ada".into()), tags: Some(vec!["vip".into()]), ..Member::default() };
    mc.members().add("list-id", "ada@acme.com", &ada).await?; // status defaults to "subscribed"
    mc.members().update("list-id", "<md5 of lowercased email>", &Member {
        status: Some("unsubscribed".into()),
        ..Member::default()
    }).await?;

    let campaign = mc.campaigns().create("list-id", "regular", json!({
        "subject_line": "News", "from_name": "Acme", "reply_to": "news@acme.com",
    })).await?;
    mc.campaigns().send(campaign["id"].as_str().unwrap_or_default()).await?;
    mc.reports().get("campaign-id").await?;
    mc.automations().list(None, None).await?;
    Ok(())
}
```

`MailchimpError::Api { status, message, body }` carries Mailchimp's `detail` (or `title`) and the full error body.

## Testing

```bash
cargo test
```

## License

The MIT License (MIT). See [LICENSE](LICENSE.md).

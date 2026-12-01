//! Mailchimp Marketing API v3 client for Laravel for Rust: audiences (lists), members,
//! campaigns, reports and automations. The datacenter comes from the API key suffix.

use std::fmt;

use laravel::config::{Config, Env};
use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;
use laravel::http::client::{self, PendingRequest};
use serde_json::{Map, Value, json};

/// Package config.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MailchimpConfig {
    /// `MAILCHIMP_API_KEY`, e.g. `abc123-us21` (the suffix is the datacenter).
    pub api_key: String,
    /// Overrides the datacenter URL (e.g. a mock server). `MAILCHIMP_BASE_URL`.
    pub base_url: Option<String>,
}

/// A failed call: a non-2xx answer (with Mailchimp's `detail`/`title` and the body) or a
/// transport failure.
#[derive(Debug)]
pub enum MailchimpError {
    Api {
        status: u16,
        message: String,
        body: Value,
    },
    Http(client::Error),
}

impl fmt::Display for MailchimpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Api {
                status, message, ..
            } => write!(f, "Mailchimp API error ({status}): {message}"),
            Self::Http(error) => write!(f, "Mailchimp request failed: {error}"),
        }
    }
}

impl std::error::Error for MailchimpError {}

pub type Result<T> = std::result::Result<T, MailchimpError>;

/// `https://<dc>.api.mailchimp.com/3.0`, from the key's `-<dc>` suffix.
#[must_use]
pub fn resolve_base_url(api_key: &str) -> String {
    let datacenter = api_key.rsplit('-').next().unwrap_or(api_key);
    format!("https://{datacenter}.api.mailchimp.com/3.0")
}

fn compact(value: Value) -> Map<String, Value> {
    value
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// Mailchimp client.
#[derive(Debug, Clone, Default)]
pub struct Mailchimp {
    config: MailchimpConfig,
}

impl Mailchimp {
    #[must_use]
    pub fn new(config: MailchimpConfig) -> Self {
        Self { config }
    }

    fn http(&self) -> PendingRequest {
        let base = self
            .config
            .base_url
            .clone()
            .unwrap_or_else(|| resolve_base_url(&self.config.api_key));
        PendingRequest::new()
            .base_url(base.trim_end_matches('/'))
            .basic_auth("anystring", &self.config.api_key)
            .accept_json()
    }

    async fn send(request: PendingRequest) -> Result<Value> {
        let response = request.send().await.map_err(MailchimpError::Http)?;
        let body: Value = response.json().unwrap_or(Value::Null);
        if response.failed() {
            let status = response.status().as_u16();
            let message = body["detail"]
                .as_str()
                .or_else(|| body["title"].as_str())
                .map_or_else(
                    || format!("Mailchimp API error (HTTP {status})."),
                    str::to_owned,
                );
            return Err(MailchimpError::Api {
                status,
                message,
                body,
            });
        }
        Ok(if body.is_null() { json!({}) } else { body })
    }

    /// `GET`; `null` query values are dropped.
    ///
    /// # Errors
    ///
    /// See [`MailchimpError`].
    pub async fn get(&self, path: &str, query: Value) -> Result<Value> {
        let query = compact(query);
        let request = self.http().get(path);
        Self::send(if query.is_empty() {
            request
        } else {
            request.query(query)
        })
        .await
    }

    /// # Errors
    ///
    /// See [`MailchimpError`].
    pub async fn post(&self, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http().post(path).json(body)).await
    }

    /// # Errors
    ///
    /// See [`MailchimpError`].
    pub async fn patch(&self, path: &str, body: Value) -> Result<Value> {
        Self::send(self.http().patch(path).json(body)).await
    }

    #[must_use]
    pub fn lists(&self) -> Lists<'_> {
        Lists(self)
    }

    #[must_use]
    pub fn members(&self) -> Members<'_> {
        Members(self)
    }

    #[must_use]
    pub fn campaigns(&self) -> Campaigns<'_> {
        Campaigns(self)
    }

    #[must_use]
    pub fn reports(&self) -> Reports<'_> {
        Reports(self)
    }

    #[must_use]
    pub fn automations(&self) -> Automations<'_> {
        Automations(self)
    }
}

/// Audiences.
pub struct Lists<'a>(&'a Mailchimp);

#[allow(clippy::missing_errors_doc)]
impl Lists<'_> {
    pub async fn list(&self, count: Option<u32>, offset: Option<u32>) -> Result<Value> {
        self.0
            .get("/lists", json!({ "count": count, "offset": offset }))
            .await
    }
    pub async fn get(&self, list_id: &str) -> Result<Value> {
        self.0.get(&format!("/lists/{list_id}"), Value::Null).await
    }
}

/// Fields for adding or updating a member. `None` fields are left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Member {
    /// `subscribed`, `unsubscribed`, `cleaned`, `pending` or `transactional`.
    pub status: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub tags: Option<Vec<String>>,
}

impl Member {
    fn payload(&self, email: Option<&str>) -> Value {
        let merge = compact(json!({ "FNAME": self.first_name, "LNAME": self.last_name }));
        Value::Object(compact(json!({
            "email_address": email,
            "status": self.status,
            "merge_fields": if merge.is_empty() { Value::Null } else { Value::Object(merge) },
            "tags": self.tags,
        })))
    }
}

/// Audience members.
pub struct Members<'a>(&'a Mailchimp);

#[allow(clippy::missing_errors_doc)]
impl Members<'_> {
    pub async fn list(
        &self,
        list_id: &str,
        count: Option<u32>,
        offset: Option<u32>,
        status: Option<&str>,
    ) -> Result<Value> {
        self.0
            .get(
                &format!("/lists/{list_id}/members"),
                json!({ "count": count, "offset": offset, "status": status }),
            )
            .await
    }
    /// Add a member; `status` defaults to `subscribed` when not set.
    pub async fn add(&self, list_id: &str, email: &str, member: &Member) -> Result<Value> {
        let mut member = member.clone();
        member.status.get_or_insert_with(|| "subscribed".into());
        self.0
            .post(
                &format!("/lists/{list_id}/members"),
                member.payload(Some(email)),
            )
            .await
    }
    /// `subscriber_hash` is the MD5 of the lowercased email.
    pub async fn update(
        &self,
        list_id: &str,
        subscriber_hash: &str,
        member: &Member,
    ) -> Result<Value> {
        self.0
            .patch(
                &format!("/lists/{list_id}/members/{subscriber_hash}"),
                member.payload(None),
            )
            .await
    }
}

/// Campaigns.
pub struct Campaigns<'a>(&'a Mailchimp);

#[allow(clippy::missing_errors_doc)]
impl Campaigns<'_> {
    pub async fn list(
        &self,
        count: Option<u32>,
        offset: Option<u32>,
        status: Option<&str>,
        kind: Option<&str>,
    ) -> Result<Value> {
        self.0
            .get(
                "/campaigns",
                json!({ "count": count, "offset": offset, "status": status, "type": kind }),
            )
            .await
    }
    pub async fn get(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .get(&format!("/campaigns/{campaign_id}"), Value::Null)
            .await
    }
    /// `settings` holds `subject_line`, `from_name`, `reply_to`, `title`, ...
    pub async fn create(&self, list_id: &str, kind: &str, settings: Value) -> Result<Value> {
        self.0
            .post(
                "/campaigns",
                json!({
                    "type": kind,
                    "recipients": { "list_id": list_id },
                    "settings": Value::Object(compact(settings)),
                }),
            )
            .await
    }
    pub async fn send(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .post(&format!("/campaigns/{campaign_id}/actions/send"), json!({}))
            .await
    }
}

/// Campaign reports.
pub struct Reports<'a>(&'a Mailchimp);

#[allow(clippy::missing_errors_doc)]
impl Reports<'_> {
    pub async fn get(&self, campaign_id: &str) -> Result<Value> {
        self.0
            .get(&format!("/reports/{campaign_id}"), Value::Null)
            .await
    }
}

/// Classic automations.
pub struct Automations<'a>(&'a Mailchimp);

#[allow(clippy::missing_errors_doc)]
impl Automations<'_> {
    pub async fn list(&self, count: Option<u32>, offset: Option<u32>) -> Result<Value> {
        self.0
            .get("/automations", json!({ "count": count, "offset": offset }))
            .await
    }
}

/// Reads `MAILCHIMP_*` env vars and registers a shared [`Mailchimp`] client.
pub struct MailchimpServiceProvider;

impl ServiceProvider for MailchimpServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.set(MailchimpConfig {
            api_key: env.get("MAILCHIMP_API_KEY").unwrap_or_default(),
            base_url: env.get("MAILCHIMP_BASE_URL"),
        });
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<MailchimpConfig>().clone();
        app.instance(Mailchimp::new(config));
    }
}

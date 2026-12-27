use laravel::Application;
use laravel::config::Env;
use laravel::http::client;
use laravel_rust_mailchimp::{
    Mailchimp, MailchimpConfig, MailchimpError, MailchimpServiceProvider, Member, resolve_base_url,
};
use serde_json::{Value, json};

fn mailchimp() -> Mailchimp {
    Mailchimp::new(MailchimpConfig {
        api_key: "key-us21".into(),
        base_url: None,
    })
}

fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

#[test]
fn datacenter_comes_from_the_key() {
    assert_eq!(
        resolve_base_url("abc-us21"),
        "https://us21.api.mailchimp.com/3.0"
    );
}

#[tokio::test]
async fn adds_members_with_merge_fields_and_basic_auth() {
    app()
        .scope(async || {
            let http = client::fake().with("*", json!({ "id": "x" }));

            mailchimp()
                .members()
                .add(
                    "L1",
                    "ada@acme.test",
                    &Member {
                        first_name: Some("Ada".into()),
                        tags: Some(vec!["vip".into()]),
                        ..Member::default()
                    },
                )
                .await
                .unwrap();
            mailchimp()
                .members()
                .update(
                    "L1",
                    "hash",
                    &Member {
                        status: Some("unsubscribed".into()),
                        ..Member::default()
                    },
                )
                .await
                .unwrap();

            let sent = http.sent();
            assert_eq!(
                sent[0].url(),
                "https://us21.api.mailchimp.com/3.0/lists/L1/members"
            );
            assert!(
                sent[0]
                    .header("authorization")
                    .unwrap()
                    .starts_with("Basic ")
            );
            let added: Value = sent[0].json().unwrap();
            assert_eq!(
                added,
                json!({
                    "email_address": "ada@acme.test", "status": "subscribed",
                    "merge_fields": { "FNAME": "Ada" }, "tags": ["vip"],
                })
            );
            assert_eq!(sent[1].method().as_str(), "PATCH");
            let updated: Value = sent[1].json().unwrap();
            assert_eq!(updated, json!({ "status": "unsubscribed" }));
        })
        .await;
}

#[tokio::test]
async fn errors_use_detail() {
    app()
        .scope(async || {
            let _http = client::fake().with(
                "*",
                client::response()
                    .status(400)
                    .json(json!({ "title": "Member Exists", "detail": "ada is already a member" })),
            );
            let Err(MailchimpError::Api {
                status, message, ..
            }) = mailchimp().lists().get("L1").await
            else {
                panic!("expected an API error");
            };
            assert_eq!((status, message.as_str()), (400, "ada is already a member"));
        })
        .await;
}

#[tokio::test]
async fn provider_registers_the_client() {
    let env =
        Env::from_iter::<Vec<(String, String)>>(vec![("MAILCHIMP_API_KEY".into(), "k-us5".into())]);
    let app = Application::configure()
        .replace_env(env)
        .with_providers(|providers| {
            providers.add(MailchimpServiceProvider);
        })
        .create();
    app.scope(async || {
        let http = client::fake();
        let mc = laravel::container::resolve::<Mailchimp>().await.unwrap();
        mc.reports().get("C1").await.unwrap();
        http.assert_sent(|r| r.url() == "https://us5.api.mailchimp.com/3.0/reports/C1");
    })
    .await;
}

use lunarlight_http::Method;
use lunarlight_testkit::exchange::{header, response as answer};

use super::*;
use crate::testing::{discord, secret, sent, slack};

const BOT: &str = "B123456";
const APP: &str = "A123456";

fn account() -> Account {
    Account::kept(Vendor::Slack, BOT).unwrap()
}

#[test]
fn an_account_s_app_is_asked_of_slack_by_its_bot() {
    let request = slack().app(&account()).unwrap();
    let (method, url, _) = sent(&request);
    assert_eq!(method, Method::Get);
    assert_eq!(url, "https://slack.com/api/bots.info?bot=B123456");
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert_eq!(
        header(&request, "authorization").as_deref(),
        Some("Bearer xoxb-hidden")
    );
    let within = slack().in_team("T0123").unwrap();
    let (_, url, _) = sent(&within.app(&account()).unwrap());
    assert_eq!(
        url,
        "https://slack.com/api/bots.info?bot=B123456&team_id=T0123"
    );
}

#[test]
fn slack_s_answer_names_the_app_of_the_bot_asked_about() {
    let scoped = slack()
        .read_whoami(&answer(
            200,
            &[("X-OAuth-Scopes", "users:read")],
            r#"{"ok":true,"bot_id":"B123456"}"#,
        ))
        .unwrap();
    assert_eq!(scoped.app(), None);
    let read = |body: &str| slack().read_app(&scoped, &answer(200, &[], body));
    let named = read(r#"{"ok":true,"bot":{"id":"B123456","app_id":"A123456"}}"#).unwrap();
    assert_eq!((named.id(), named.app()), (Some(BOT), Some(APP)));
    assert_eq!(named.scopes(), scoped.scopes(), "what it knew is kept");
    for unnamed in [
        r#"{"ok":true}"#,
        r#"{"ok":true,"bot":{"id":"B123456"}}"#,
        r#"{"ok":true,"bot":{"app_id":"A123456"}}"#,
        r#"{"ok":true,"bot":{"id":"B654321","app_id":"A123456"}}"#,
        r#"{"ok":true,"bot":{"id":"B123456","app_id":"another"}}"#,
    ] {
        let error = read(unnamed).unwrap_err();
        assert_eq!(
            (error.reason(), error.status()),
            (Kind::BadId, Some(200)),
            "{unnamed}"
        );
    }
    let refused = read(r#"{"ok":false,"error":"missing_scope","needed":"users:read"}"#);
    let error = refused.unwrap_err();
    assert_eq!(
        (error.reason(), error.needed()),
        (Kind::AuthFailed, Some("users:read"))
    );
}

#[test]
fn only_slack_s_web_api_names_a_bot_s_app() {
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap();
    let theirs = Account::kept(Vendor::Discord, "9").unwrap();
    let said = answer(200, &[], "{}");
    for (target, account, kind) in [
        (&hook, &account(), Kind::Unsupported),
        (&discord(), &theirs, Kind::Unsupported),
        (&slack(), &theirs, Kind::BadId),
    ] {
        assert_eq!(target.app(account).unwrap_err().reason(), kind);
        assert_eq!(target.read_app(account, &said).unwrap_err().reason(), kind);
    }
}

#[test]
fn an_app_kept_is_written_as_slack_writes_one() {
    let longest = format!("A{}", "0".repeat(MOST_ID_BYTES - 1));
    for app in [APP, "A12", longest.as_str()] {
        assert_eq!(account().of_app(app).unwrap().app(), Some(app));
    }
    let over = format!("{longest}0");
    for app in ["", "A1", "B123456", "a123456", "A12 3", over.as_str()] {
        let error = account().of_app(app).unwrap_err();
        assert_eq!(error.reason(), Kind::BadId, "{app}");
    }
    let theirs = Account::kept(Vendor::Discord, "9").unwrap();
    let error = theirs.of_app(APP).unwrap_err();
    assert_eq!(
        (error.reason(), error.vendor()),
        (Kind::Unsupported, Some(Vendor::Discord))
    );
}

#[test]
fn a_message_of_another_app_is_not_the_account_s() {
    let page = answer(
        200,
        &[],
        r#"{"ok":true,"messages":[
            {"ts":"4.1","bot_id":"B123456","app_id":"A123456"},
            {"ts":"3.1","bot_id":"B123456","app_id":"A654321"},
            {"ts":"2.1","bot_id":"B123456"},
            {"ts":"1.1","bot_id":"B654321","app_id":"A123456"},
            {"ts":"0.1","bot_id":"B123456","app_id":"not an app"}
        ]}"#,
    );
    let found = |account: &Account| -> Vec<(String, Option<String>)> {
        slack()
            .read_history(account, &page)
            .unwrap()
            .found()
            .iter()
            .map(|found| {
                (
                    found.posted().id().unwrap_or_default().to_owned(),
                    found.app().map(ToOwned::to_owned),
                )
            })
            .collect()
    };
    let named = |ts: &str, app: Option<&str>| (ts.to_owned(), app.map(ToOwned::to_owned));
    assert_eq!(
        found(&account().of_app(APP).unwrap()),
        [named("4.1", Some(APP))]
    );
    // An account of no app named tells a message by its bot alone.
    assert_eq!(
        found(&account()),
        [
            named("4.1", Some(APP)),
            named("3.1", Some("A654321")),
            named("2.1", None),
            named("0.1", None),
        ]
    );
}

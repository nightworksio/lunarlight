use lunarlight_http::Method;
use lunarlight_testkit::exchange::response;

use super::*;
use crate::testing::{discord, secret, slack};

#[test]
fn a_channel_is_asked_of_slack_s_web_api_alone() {
    let request = slack().conversation().unwrap();
    assert_eq!(request.method, Method::Get);
    assert_eq!(
        request.url.expose().as_str(),
        "https://slack.com/api/conversations.info?channel=C0123"
    );
    assert_eq!(
        slack()
            .in_team("T0123ABCD")
            .unwrap()
            .conversation()
            .unwrap()
            .url
            .expose()
            .as_str(),
        "https://slack.com/api/conversations.info?channel=C0123&team_id=T0123ABCD"
    );
    let hook = Target::slack_webhook(secret("https://hooks.slack.com/services/T/B/x")).unwrap();
    for target in [hook, discord()] {
        assert_eq!(
            target.conversation().unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_channel_is_read_as_slack_says_it_is() {
    let read = |channel: &str| {
        slack().read_conversation(&response(
            200,
            &[],
            format!(r#"{{"ok":true,"channel":{channel}}}"#),
        ))
    };
    let open =
        read(r#"{"is_private":false,"is_archived":false,"is_shared":false,"is_ext_shared":false}"#)
            .unwrap();
    assert_eq!(
        [
            open.private(),
            open.archived(),
            open.shared(),
            open.externally_shared(),
            open.pending_externally_shared(),
            open.org_shared(),
        ],
        [false; 6]
    );
    let everything = read(
        r#"{"is_private":true,"is_archived":true,"is_shared":true,"is_ext_shared":true,"is_pending_ext_shared":true,"is_org_shared":true}"#,
    )
    .unwrap();
    assert_eq!(
        [
            everything.private(),
            everything.archived(),
            everything.shared(),
            everything.externally_shared(),
            everything.pending_externally_shared(),
            everything.org_shared(),
        ],
        [true; 6]
    );
    let names = ["is_private", "is_archived", "is_shared", "is_ext_shared"];
    for each in names {
        let said = |missing: bool| {
            names
                .iter()
                .filter(|name| !missing || **name != each)
                .map(|name| {
                    if *name == each {
                        format!(r#""{name}":"yes""#)
                    } else {
                        format!(r#""{name}":true"#)
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        };
        for missing in [false, true] {
            let error = read(&format!("{{{}}}", said(missing))).unwrap_err();
            assert_eq!(
                (error.reason(), error.status()),
                (Kind::Refused, Some(200)),
                "{each}"
            );
        }
    }
    let error = slack()
        .read_conversation(&response(200, &[], r#"{"ok":true}"#))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Refused);
    let error = slack()
        .read_conversation(&response(
            200,
            &[],
            r#"{"ok":false,"error":"missing_scope","needed":"groups:read","provided":"chat:write"}"#,
        ))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.code(), error.needed()),
        (Kind::AuthFailed, Some("missing_scope"), Some("groups:read"))
    );
}

#[test]
fn a_slack_token_names_its_scopes_and_whether_it_is_installed_across_an_organization() {
    let answer = |headers: &[(&str, &str)], body: &str| {
        slack().read_whoami(&response(200, headers, body)).unwrap()
    };
    let bot = r#"{"ok":true,"bot_id":"B1","is_enterprise_install":true}"#;
    let account = answer(
        &[("x-oauth-scopes", "chat:write, channels:history,,pins:read")],
        bot,
    );
    assert_eq!(
        account.scopes(),
        Some(
            ["chat:write", "channels:history", "pins:read"]
                .map(String::from)
                .as_slice()
        )
    );
    assert_eq!(account.enterprise_install(), Some(true));
    for (scopes, read) in [
        ("", Some(Vec::new())),
        (
            "chat:write.public,links.embed:write",
            Some(vec!["chat:write.public", "links.embed:write"]),
        ),
        ("chat:write,Admin", None),
        ("chat:write <x>", None),
    ] {
        assert_eq!(
            answer(&[("X-OAuth-Scopes", scopes)], bot)
                .scopes()
                .map(|scopes| scopes.iter().map(String::as_str).collect::<Vec<_>>()),
            read,
            "{scopes}"
        );
    }
    let long = "a,".repeat(MOST_SCOPES_BYTES / 2 + 1);
    assert_eq!(answer(&[("X-OAuth-Scopes", &long)], bot).scopes(), None);
    let plain = answer(&[], r#"{"ok":true,"bot_id":"B1"}"#);
    assert_eq!((plain.scopes(), plain.enterprise_install()), (None, None));
    let kept = Account::kept(Vendor::Slack, "B1").unwrap();
    assert_eq!((kept.scopes(), kept.enterprise_install()), (None, None));
    let other = discord()
        .read_whoami(&response(
            200,
            &[("X-OAuth-Scopes", "bot")],
            r#"{"id":"9"}"#,
        ))
        .unwrap();
    assert_eq!((other.scopes(), other.enterprise_install()), (None, None));
}

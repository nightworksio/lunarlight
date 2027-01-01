use std::time::Duration;

use lunarlight_secret::Secret;
use lunarlight_testkit::exchange::response as answer;

use super::*;
use crate::Statuses;

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn targets() -> [Target; 7] {
    [
        Target::slack_webhook(secret("https://hooks.slack.com/x")).unwrap(),
        Target::slack(secret("t"), "C1").unwrap(),
        Target::discord_webhook(secret("https://discord.com/api/webhooks/1/x")).unwrap(),
        Target::discord(secret("t"), "1").unwrap(),
        Target::teams_webhook(secret("https://h.example/x")).unwrap(),
        Target::matrix("https://m.example", secret("t"), "!r:m.example").unwrap(),
        Target::mastodon("https://m.example", secret("t"), Statuses::new()).unwrap(),
    ]
}

#[test]
fn a_message_taken_is_read_with_its_id_where_the_vendor_gives_one() {
    let [
        slack_hook,
        slack,
        discord_hook,
        discord,
        teams,
        matrix,
        mastodon,
    ] = targets();
    let posted = slack_hook.read(&answer(200, &[], "ok")).unwrap();
    assert_eq!(
        (posted.vendor(), posted.id(), posted.permalink()),
        (Vendor::Slack, None, None)
    );
    let posted = slack
        .read(&answer(
            200,
            &[],
            r#"{"ok":true,"channel":"C1","ts":"1503435956.000247"}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), Some("1503435956.000247"));
    let posted = discord_hook
        .read(&answer(200, &[], r#"{"id":"1566200000000000020"}"#))
        .unwrap();
    assert_eq!(posted.id(), Some("1566200000000000020"));
    assert_eq!(discord_hook.read(&answer(204, &[], "")).unwrap().id(), None);
    let posted = discord
        .read(&answer(200, &[], r#"{"id":"1566200000000000021"}"#))
        .unwrap();
    assert_eq!(posted.id(), Some("1566200000000000021"));
    assert_eq!(teams.read(&answer(202, &[], "")).unwrap().id(), None);
    assert_eq!(
        teams.read(&answer(200, &[], r#"{"id":"x"}"#)).unwrap().id(),
        None
    );
    let posted = matrix
        .read(&answer(
            200,
            &[],
            r#"{"event_id":"$YUwRidLecu:example.com"}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), Some("$YUwRidLecu:example.com"));
    assert_eq!(
        posted.permalink(),
        Some("https://matrix.to/#/%21r%3Am.example/%24YUwRidLecu%3Aexample.com")
    );
    let posted = mastodon
        .read(&answer(
            200,
            &[],
            r#"{"id":"103704874086360371","url":"https://m.example/@a/103704874086360371"}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), Some("103704874086360371"));
    assert_eq!(
        posted.permalink(),
        Some("https://m.example/@a/103704874086360371")
    );
}

#[test]
fn an_id_not_written_as_its_vendor_writes_one_is_not_kept() {
    let [_, slack, _, discord, _, matrix, mastodon] = targets();
    assert_eq!(
        slack
            .read(&answer(200, &[], r#"{"ok":true,"ts":"x.1"}"#))
            .unwrap()
            .id(),
        None
    );
    assert_eq!(
        slack
            .read(&answer(200, &[], r#"{"ok":true,"channel":"C1"}"#))
            .unwrap()
            .id(),
        None
    );
    assert_eq!(
        discord
            .read(&answer(200, &[], r#"{"id":"12a"}"#))
            .unwrap()
            .id(),
        None
    );
    assert_eq!(
        discord.read(&answer(200, &[], r#"{"id":1}"#)).unwrap().id(),
        None
    );
    assert_eq!(
        discord
            .read(&answer(200, &[], r#"{"id":"1","id":"2"}"#))
            .unwrap()
            .id(),
        None
    );
    assert_eq!(matrix.read(&answer(200, &[], "{}")).unwrap().id(), None);
    assert_eq!(
        matrix
            .read(&answer(200, &[], r#"{"event_id":"$a\"b"}"#))
            .unwrap()
            .id(),
        None
    );
    // A Teams bot's activity is taken whatever its id is, and an id that is
    // a step through a path is not kept.
    let teams = Target::teams_bot("https://smba.example/teams", secret("t"), "19:a").unwrap();
    for (id, kept) in [(".", None), ("..", None), ("...", Some("..."))] {
        let answered = format!(r#"{{"id":"{id}"}}"#);
        assert_eq!(teams.read(&answer(201, &[], &answered)).unwrap().id(), kept);
    }
    let posted = mastodon
        .read(&answer(200, &[], r#"{"id":"1 2","url":"javascript:x"}"#))
        .unwrap();
    assert_eq!((posted.id(), posted.permalink()), (None, None));
    let long = format!(r#"{{"id":"{}"}}"#, "1".repeat(MOST_ID_BYTES + 1));
    assert_eq!(mastodon.read(&answer(200, &[], &long)).unwrap().id(), None);
    let huge = format!(r#"{{"id":"1","x":"{}"}}"#, "a".repeat(MOST_ANSWER_BYTES));
    assert_eq!(mastodon.read(&answer(200, &[], &huge)).unwrap().id(), None);
}

#[test]
fn an_id_kept_by_the_caller_is_held_to_its_vendor_s_shape() {
    for (vendor, id) in [
        (Vendor::Slack, "1.2"),
        (Vendor::Discord, "1"),
        (Vendor::Matrix, "$a:b"),
        (Vendor::Mastodon, "01HZ-x_y"),
        (Vendor::Teams, "1:1fJ-x_Y.z"),
        (Vendor::Teams, "1481567603816"),
        (Vendor::Teams, "..."),
        (Vendor::Teams, ".a"),
    ] {
        let posted = Posted::kept(vendor, id).unwrap();
        assert_eq!(
            (posted.vendor(), posted.id(), posted.permalink()),
            (vendor, Some(id), None)
        );
    }
    for (vendor, id) in [
        (Vendor::Slack, "1."),
        (Vendor::Slack, ".1"),
        (Vendor::Slack, "12"),
        (Vendor::Discord, ""),
        (Vendor::Matrix, "$"),
        (Vendor::Matrix, "a"),
        (Vendor::Matrix, "$a\\b"),
        (Vendor::Mastodon, ""),
        (Vendor::Mastodon, "a.b"),
        (Vendor::Teams, ""),
        (Vendor::Teams, "a b"),
        (Vendor::Teams, "a\"b"),
        (Vendor::Teams, "a\\b"),
        (Vendor::Teams, "."),
        (Vendor::Teams, ".."),
    ] {
        assert_eq!(
            Posted::kept(vendor, id).unwrap_err().reason(),
            Kind::BadId,
            "{vendor:?} {id}"
        );
    }
}

/// The kind, the code and the wait of `target`'s reading of an answer.
fn refused(target: &Target, response: &Response) -> (Kind, Option<String>, Option<Duration>) {
    let error = target.read(response).unwrap_err();
    assert_eq!(error.status(), Some(response.status));
    assert_eq!(error.vendor(), Some(target.vendor()));
    (
        error.reason(),
        error.code().map(ToOwned::to_owned),
        error.retry_after(),
    )
}

#[test]
fn a_slack_refusal_is_read_by_its_word() {
    let [hook, api, ..] = targets();
    let seconds = Duration::from_secs;
    for (target, response, expected) in [
        (
            &hook,
            answer(404, &[], "no_service"),
            (Kind::Gone, Some("no_service"), None),
        ),
        (
            &hook,
            answer(410, &[], "channel_is_archived"),
            (Kind::Gone, Some("channel_is_archived"), None),
        ),
        (
            &hook,
            answer(400, &[], "invalid_payload"),
            (Kind::Refused, Some("invalid_payload"), None),
        ),
        (
            &hook,
            answer(403, &[], "action_prohibited"),
            (Kind::AuthFailed, Some("action_prohibited"), None),
        ),
        (
            &hook,
            answer(403, &[], "invalid_token"),
            (Kind::AuthFailed, Some("invalid_token"), None),
        ),
        (
            &hook,
            answer(404, &[], "a sentence, not a word"),
            (Kind::Gone, None, None),
        ),
        (
            &hook,
            answer(429, &[("Retry-After", "7")], ""),
            (Kind::RateLimited, None, Some(seconds(7))),
        ),
        (
            &api,
            answer(200, &[], r#"{"ok":false,"error":"channel_not_found"}"#),
            (Kind::Gone, Some("channel_not_found"), None),
        ),
        (
            &api,
            answer(
                200,
                &[],
                r#"{"ok":false,"error":"missing_scope","needed":"chat:write"}"#,
            ),
            (Kind::AuthFailed, Some("missing_scope"), None),
        ),
        (
            &api,
            answer(200, &[], r#"{"ok":false}"#),
            (Kind::Refused, None, None),
        ),
        (&api, answer(200, &[], "ok"), (Kind::Refused, None, None)),
        (
            &api,
            answer(200, &[], r#"{"ok":false,"error":"msg_too_long"}"#),
            (Kind::TooLarge, Some("msg_too_long"), None),
        ),
        (
            &api,
            answer(200, &[], r#"{"ok":false,"error":"fatal_error"}"#),
            (Kind::Down, Some("fatal_error"), None),
        ),
        (
            &api,
            answer(
                429,
                &[("Retry-After", "7")],
                r#"{"ok":false,"error":"ratelimited"}"#,
            ),
            (Kind::RateLimited, Some("ratelimited"), Some(seconds(7))),
        ),
        (
            &api,
            answer(403, &[], r#"{"ok":false,"error":"invalid_auth"}"#),
            (Kind::AuthFailed, Some("invalid_auth"), None),
        ),
        (
            &api,
            answer(502, &[("Retry-After", "30")], ""),
            (Kind::Down, None, Some(seconds(30))),
        ),
        (&api, answer(404, &[], ""), (Kind::Refused, None, None)),
    ] {
        let (kind, code, wait) = expected;
        assert_eq!(
            refused(target, &response),
            (kind, code.map(ToOwned::to_owned), wait),
            "{response:?}"
        );
    }
}

#[test]
fn a_discord_refusal_is_read_by_its_code_and_its_wait() {
    let [_, _, hook, bot, ..] = targets();
    for (target, response, expected) in [
        (
            &bot,
            answer(
                429,
                &[("Retry-After", "2")],
                r#"{"message":"You are being rate limited.","retry_after":1.5,"global":false}"#,
            ),
            (Kind::RateLimited, None, Some(Duration::from_millis(1_500))),
        ),
        (
            &bot,
            answer(429, &[("Retry-After", "2")], r#"{"retry_after":-1}"#),
            (Kind::RateLimited, None, Some(Duration::from_secs(2))),
        ),
        (
            &bot,
            answer(
                403,
                &[],
                r#"{"message":"Missing Permissions","code":50013}"#,
            ),
            (Kind::AuthFailed, Some("50013"), None),
        ),
        (
            &bot,
            answer(404, &[], r#"{"message":"Unknown Channel","code":10003}"#),
            (Kind::Gone, Some("10003"), None),
        ),
        (
            &bot,
            answer(404, &[], r#"{"message":"Unknown","code":"x"}"#),
            (Kind::Refused, None, None),
        ),
        (
            &hook,
            answer(404, &[], r#"{"message":"Unknown Webhook","code":10015}"#),
            (Kind::Gone, Some("10015"), None),
        ),
        (
            &hook,
            answer(
                413,
                &[],
                r#"{"message":"Request entity too large","code":40005}"#,
            ),
            (Kind::TooLarge, Some("40005"), None),
        ),
        (
            &hook,
            answer(400, &[], r#"{"message":"Invalid Form Body","code":50035}"#),
            (Kind::Refused, Some("50035"), None),
        ),
    ] {
        let (kind, code, wait) = expected;
        assert_eq!(
            refused(target, &response),
            (kind, code.map(ToOwned::to_owned), wait),
            "{response:?}"
        );
    }
}

#[test]
fn a_teams_refusal_is_read_by_its_code_and_its_wait() {
    let [.., teams, _, _] = targets();
    for (target, response, expected) in [
        (
            &teams,
            answer(
                400,
                &[("Content-Type", "application/json")],
                r#"{"error":{"code":"TriggerInputSchemaMismatch","message":"no"}}"#,
            ),
            (Kind::Refused, Some("TriggerInputSchemaMismatch"), None),
        ),
        (
            &teams,
            answer(404, &[], "workflow not found"),
            (Kind::Gone, None, None),
        ),
        (
            &teams,
            answer(429, &[("Retry-After", "7")], ""),
            (Kind::RateLimited, None, Some(Duration::from_secs(7))),
        ),
        (&teams, answer(413, &[], ""), (Kind::TooLarge, None, None)),
    ] {
        let (kind, code, wait) = expected;
        assert_eq!(
            refused(target, &response),
            (kind, code.map(ToOwned::to_owned), wait),
            "{response:?}"
        );
    }
}

#[test]
fn a_matrix_and_mastodon_refusal_is_read_by_its_code_and_its_wait() {
    let [.., matrix, mastodon] = targets();
    for (target, response, expected) in [
        (
            &matrix,
            answer(
                429,
                &[("Retry-After", "9")],
                r#"{"errcode":"M_LIMIT_EXCEEDED","retry_after_ms":2500}"#,
            ),
            (
                Kind::RateLimited,
                Some("M_LIMIT_EXCEEDED"),
                Some(Duration::from_millis(2_500)),
            ),
        ),
        (
            &matrix,
            answer(400, &[], r#"{"errcode":"M_LIMIT_EXCEEDED"}"#),
            (Kind::RateLimited, Some("M_LIMIT_EXCEEDED"), None),
        ),
        (
            &matrix,
            answer(
                403,
                &[],
                r#"{"errcode":"M_FORBIDDEN","error":"not in room"}"#,
            ),
            (Kind::AuthFailed, Some("M_FORBIDDEN"), None),
        ),
        (
            &matrix,
            answer(413, &[], r#"{"errcode":"M_TOO_LARGE"}"#),
            (Kind::TooLarge, Some("M_TOO_LARGE"), None),
        ),
        (
            &matrix,
            answer(404, &[], r#"{"errcode":"M_NOT_FOUND"}"#),
            (Kind::Refused, Some("M_NOT_FOUND"), None),
        ),
        (
            &mastodon,
            answer(
                429,
                &[
                    ("Date", "Sat, 31 Oct 2026 12:03:30 GMT"),
                    ("X-RateLimit-Reset", "2026-10-31T12:05:00.000Z"),
                ],
                r#"{"error":"Too many requests"}"#,
            ),
            (Kind::RateLimited, None, Some(Duration::from_secs(90))),
        ),
        (
            &mastodon,
            answer(
                503,
                &[("Retry-After", "30")],
                r#"{"error":"Service unavailable"}"#,
            ),
            (Kind::Down, None, Some(Duration::from_secs(30))),
        ),
        (
            &mastodon,
            answer(
                422,
                &[],
                r#"{"error":"Validation failed: Text character limit of 500 exceeded"}"#,
            ),
            (Kind::Refused, None, None),
        ),
        (
            &mastodon,
            answer(401, &[], ""),
            (Kind::AuthFailed, None, None),
        ),
    ] {
        let (kind, code, wait) = expected;
        assert_eq!(
            refused(target, &response),
            (kind, code.map(ToOwned::to_owned), wait),
            "{response:?}"
        );
    }
}

#[test]
fn a_vendor_s_code_names_the_kind_whatever_the_status_says() {
    let [_, api, _, discord, _, matrix, _] = targets();
    for (target, body, kind) in [
        (
            &api,
            r#"{"ok":false,"error":"ratelimited"}"#,
            Kind::RateLimited,
        ),
        (
            &api,
            r#"{"ok":false,"error":"token_expired"}"#,
            Kind::AuthFailed,
        ),
        (&discord, r#"{"code":50001}"#, Kind::AuthFailed),
        (&discord, r#"{"code":40005}"#, Kind::TooLarge),
        (
            &matrix,
            r#"{"errcode":"M_UNKNOWN_TOKEN"}"#,
            Kind::AuthFailed,
        ),
        (&matrix, r#"{"errcode":"M_TOO_LARGE"}"#, Kind::TooLarge),
    ] {
        assert_eq!(refused(target, &answer(400, &[], body)).0, kind, "{body}");
    }
}

/// A wait in a body is read as `lunarlight-json` reads a span of time, a
/// fraction and an exponent as they are written, and before the headers.
#[test]
fn a_wait_the_body_names_is_read_as_it_is_written() {
    let [_, _, _, discord, _, matrix, _] = targets();
    for (target, body, wait) in [
        (
            &matrix,
            r#"{"errcode":"M_LIMIT_EXCEEDED","retry_after_ms":2500.5}"#,
            Duration::from_micros(2_500_500),
        ),
        (
            &matrix,
            r#"{"errcode":"M_LIMIT_EXCEEDED","retry_after_ms":1e3}"#,
            Duration::from_secs(1),
        ),
        (
            &discord,
            r#"{"retry_after":2.5e-1}"#,
            Duration::from_millis(250),
        ),
        (
            &discord,
            r#"{"retry_after":0.1}"#,
            Duration::from_millis(100),
        ),
    ] {
        let response = answer(429, &[("Retry-After", "9")], body);
        assert_eq!(refused(target, &response).2, Some(wait), "{body}");
    }
}

#[test]
fn a_wait_the_body_does_not_name_is_the_one_the_headers_give() {
    let [_, _, _, discord, _, matrix, _] = targets();
    for (target, body) in [
        (&discord, r#"{"message":"You are being rate limited."}"#),
        (&discord, r#"{"retry_after":"soon"}"#),
        (&discord, "Too Many Requests"),
        (&matrix, r#"{"errcode":"M_LIMIT_EXCEEDED"}"#),
        (
            &matrix,
            r#"{"errcode":"M_LIMIT_EXCEEDED","retry_after_ms":"soon"}"#,
        ),
        (
            &matrix,
            r#"{"errcode":"M_LIMIT_EXCEEDED","retry_after_ms":-5}"#,
        ),
        (&discord, r#"{"retry_after":1e400}"#),
    ] {
        let response = answer(429, &[("Retry-After", "7")], body);
        assert_eq!(
            refused(target, &response).2,
            Some(Duration::from_secs(7)),
            "{body}"
        );
    }
}

#[test]
fn what_the_vendor_said_is_an_excerpt_withheld() {
    let [_, slack, ..] = targets();
    // A bot token's shape, put together here so that no scanner of this
    // file takes it for one.
    let token = [
        "xoxb",
        "123456789012",
        "1234567890123",
        "abcdefghijklmnopqrstuvwx",
    ]
    .join("-");
    let body = format!(r#"{{"ok":false,"error":"invalid_auth","said":"token={token}"}}"#);
    let error = slack.read(&answer(403, &[], &body)).unwrap_err();
    let said = error.said().unwrap().as_str();
    assert!(!said.contains("abcdefghijklmnopqrstuvwx"), "{said}");
    assert!(!error.to_string().contains("token"));
}

#[test]
fn a_redirect_is_a_refusal() {
    for target in targets() {
        let error = target
            .read(&answer(
                302,
                &[("Location", "https://elsewhere.example")],
                "",
            ))
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Refused);
    }
}

fn notices() -> [Target; 2] {
    [
        Target::ntfy("https://ntfy.sh", secret("a"), None).unwrap(),
        Target::gotify("https://g.example", secret("t")).unwrap(),
    ]
}

#[test]
fn an_ntfy_or_gotify_notice_taken_is_read_with_its_id() {
    let [ntfy, gotify] = notices();
    let posted = ntfy
        .read(&answer(
            200,
            &[],
            r#"{"id":"sPs71M8A2T","time":1643935928,"event":"message","topic":"a","message":"x"}"#,
        ))
        .unwrap();
    assert_eq!(
        (posted.vendor(), posted.id(), posted.permalink()),
        (Vendor::Ntfy, Some("sPs71M8A2T"), None)
    );
    let posted = gotify
        .read(&answer(
            200,
            &[],
            r#"{"id":25,"appid":5,"message":"x","title":"t","priority":5}"#,
        ))
        .unwrap();
    assert_eq!(posted.id(), Some("25"));
    for (target, body) in [
        (&ntfy, r#"{"id":"a-b"}"#),
        (&ntfy, r#"{"id":7}"#),
        (&gotify, r#"{"id":"25"}"#),
        (&gotify, r#"{"id":2.5}"#),
        (&gotify, r#"{"id":-1}"#),
    ] {
        assert_eq!(
            target.read(&answer(200, &[], body)).unwrap().id(),
            None,
            "{body}"
        );
    }
    assert_eq!(Posted::kept(Vendor::Gotify, "25").unwrap().id(), Some("25"));
    assert_eq!(
        Posted::kept(Vendor::Ntfy, "x_y").unwrap_err().reason(),
        Kind::BadId
    );
}

#[test]
fn an_ntfy_or_gotify_refusal_is_read_by_its_status_and_ntfy_s_code() {
    let [ntfy, gotify] = notices();
    for (target, response, expected) in [
        (
            &ntfy,
            answer(
                429,
                &[("Retry-After", "7")],
                r#"{"code":42901,"http":429,"error":"limit reached: too many requests","link":"https://ntfy.sh/docs/publish/#limitations"}"#,
            ),
            (
                Kind::RateLimited,
                Some("42901"),
                Some(Duration::from_secs(7)),
            ),
        ),
        (
            &ntfy,
            answer(
                403,
                &[],
                r#"{"code":40301,"http":403,"error":"forbidden","link":"https://ntfy.sh/docs/publish/#authentication"}"#,
            ),
            (Kind::AuthFailed, Some("40301"), None),
        ),
        (
            &ntfy,
            answer(
                413,
                &[],
                r#"{"code":41301,"http":413,"error":"invalid request: entity too large"}"#,
            ),
            (Kind::TooLarge, Some("41301"), None),
        ),
        (
            &gotify,
            answer(
                401,
                &[],
                r#"{"error":"Unauthorized","errorCode":401,"errorDescription":"you need to provide a valid access token or user credentials to access this api"}"#,
            ),
            (Kind::AuthFailed, None, None),
        ),
        (
            &gotify,
            answer(
                400,
                &[],
                r#"{"error":"Bad Request","errorCode":400,"errorDescription":"Field 'message' is required"}"#,
            ),
            (Kind::Refused, None, None),
        ),
        (&gotify, answer(503, &[], ""), (Kind::Down, None, None)),
    ] {
        let (kind, code, wait) = refused(target, &response);
        assert_eq!((kind, code.as_deref(), wait), expected);
    }
}

#[test]
fn a_status_no_code_tells_is_read_as_every_client_reads_it() {
    let [hook, ..] = targets();
    let wait = Some(Duration::from_secs(20));
    for (response, expected) in [
        // A 403 that asks for a wait is a rate limit, and one that does not
        // a token refused.
        (
            answer(403, &[("Retry-After", "20")], ""),
            (Kind::RateLimited, None, wait),
        ),
        (answer(403, &[], ""), (Kind::AuthFailed, None, None)),
        (answer(408, &[], ""), (Kind::Down, None, None)),
        // No try cures a 501, and a 402 is no outage.
        (answer(501, &[], ""), (Kind::Refused, None, None)),
        (answer(402, &[], ""), (Kind::Refused, None, None)),
    ] {
        let (kind, code, wait) = refused(&hook, &response);
        assert_eq!((kind, code.as_deref(), wait), expected);
    }
}

fn bot() -> Target {
    Target::teams_bot(
        "https://smba.trafficmanager.net/teams/",
        secret("t"),
        "19:abc@thread.tacv2",
    )
    .unwrap()
}

#[test]
fn a_teams_bot_s_message_is_read_with_its_activity_id() {
    let posted = bot()
        .read(&answer(201, &[], r#"{"id":"1:1fJ-x_Yz"}"#))
        .unwrap();
    assert_eq!(
        (posted.vendor(), posted.id(), posted.permalink()),
        (Vendor::Teams, Some("1:1fJ-x_Yz"), None)
    );
    assert_eq!(bot().read(&answer(200, &[], "{}")).unwrap().id(), None);
}

#[test]
fn a_teams_bot_s_refusal_is_read_by_the_bot_framework_s_code() {
    let error = |code: &str| format!(r#"{{"error":{{"code":"{code}","message":"x"}}}}"#);
    for (response, expected) in [
        (
            answer(412, &[], error("PreconditionFailed")),
            (Kind::Down, Some("PreconditionFailed"), None),
        ),
        (
            answer(412, &[("Retry-After", "2")], ""),
            (Kind::Down, None, Some(Duration::from_secs(2))),
        ),
        (
            answer(404, &[], error("ConversationNotFound")),
            (Kind::Gone, Some("ConversationNotFound"), None),
        ),
        (
            answer(403, &[], error("BotNotInConversationRoster")),
            (Kind::Gone, Some("BotNotInConversationRoster"), None),
        ),
        (
            answer(403, &[], error("ConversationBlockedByUser")),
            (Kind::Gone, Some("ConversationBlockedByUser"), None),
        ),
        (
            answer(403, &[], error("BotDisabledByAdmin")),
            (Kind::AuthFailed, Some("BotDisabledByAdmin"), None),
        ),
        (
            answer(413, &[], error("MessageSizeTooBig")),
            (Kind::TooLarge, Some("MessageSizeTooBig"), None),
        ),
        (
            answer(429, &[("Retry-After", "3")], ""),
            (Kind::RateLimited, None, Some(Duration::from_secs(3))),
        ),
        (answer(404, &[], ""), (Kind::Refused, None, None)),
    ] {
        let (kind, code, wait) = refused(&bot(), &response);
        assert_eq!((kind, code.as_deref(), wait), expected);
    }
    let [.., teams, _, _] = targets();
    assert_eq!(refused(&teams, &answer(412, &[], "")).0, Kind::Refused);
}

/// What `target` keeps of the vendor's words in its refusal `response`:
/// its sentence and the scopes it says are needed.
fn worded_as(target: &Target, response: &Response) -> (Option<String>, Option<String>) {
    let error = target.read(response).unwrap_err();
    (
        error.message().map(|said| said.as_str().to_owned()),
        error.needed().map(ToOwned::to_owned),
    )
}

#[test]
fn a_refusal_keeps_the_vendor_s_own_sentence_for_why() {
    let [
        slack_hook,
        slack,
        discord_hook,
        discord,
        teams,
        matrix,
        mastodon,
    ] = targets();
    let ntfy = Target::ntfy("https://ntfy.example", secret("alerts"), None).unwrap();
    let gotify = Target::gotify("https://gotify.example", secret("t")).unwrap();
    let said = |text: &str| (Some(text.to_owned()), None);
    for (target, body, expected) in [
        (
            &discord,
            r#"{"message":"Missing Permissions","code":50013}"#,
            said("Missing Permissions"),
        ),
        (
            &discord_hook,
            r#"{"message":"Unknown Webhook","code":10015}"#,
            said("Unknown Webhook"),
        ),
        (
            &matrix,
            r#"{"errcode":"M_FORBIDDEN","error":" Not in room "}"#,
            said("Not in room"),
        ),
        (
            &mastodon,
            r#"{"error":"The access token is invalid"}"#,
            said("The access token is invalid"),
        ),
        (
            &bot(),
            r#"{"error":{"code":"BotDisabledByAdmin","message":"Disabled"}}"#,
            said("Disabled"),
        ),
        (
            &teams,
            r#"{"error":{"code":"x","message":"Not matched"}}"#,
            said("Not matched"),
        ),
        (
            &ntfy,
            r#"{"code":40301,"http":403,"error":"forbidden"}"#,
            said("forbidden"),
        ),
        (
            &gotify,
            r#"{"error":"Unauthorized","errorCode":401,"errorDescription":"no token"}"#,
            said("no token"),
        ),
        (
            &slack,
            r#"{"ok":false,"error":"channel_not_found"}"#,
            (None, None),
        ),
        (&slack_hook, "no_service", (None, None)),
        (&discord, r#"{"message":"  ","code":0}"#, (None, None)),
        (&discord, r#"{"message":7,"code":0}"#, (None, None)),
        (&matrix, r#"{"errcode":"M_FORBIDDEN"}"#, (None, None)),
        (&mastodon, "", (None, None)),
    ] {
        assert_eq!(
            worded_as(target, &answer(403, &[], body)),
            expected,
            "{body}"
        );
    }
}

#[test]
fn a_vendor_s_sentence_is_cut_and_its_credentials_withheld() {
    let [_, _, _, discord, ..] = targets();
    let long = format!(r#"{{"message":"{}","code":0}}"#, "é".repeat(MOST_SAID + 10));
    let (message, _) = worded_as(&discord, &answer(400, &[], long));
    assert_eq!(message.map(|said| said.chars().count()), Some(MOST_SAID));
    let leaked = r#"{"message":"sent Authorization: Bearer abc.def.ghi","code":0}"#;
    let (message, _) = worded_as(&discord, &answer(400, &[], leaked));
    assert!(!message.unwrap().contains("abc.def.ghi"));
}

#[test]
fn slack_s_needed_scopes_are_kept_where_they_are_written_as_scopes() {
    let [slack_hook, slack, ..] = targets();
    let missing = |needed: &str| {
        answer(
            200,
            &[],
            format!(r#"{{"ok":false,"error":"missing_scope","needed":"{needed}"}}"#),
        )
    };
    let most = "a".repeat(MOST_NEEDED_BYTES);
    for needed in [
        "chat:write",
        "chat:write,chat:write.public",
        "a_b-1",
        most.as_str(),
    ] {
        assert_eq!(
            worded_as(&slack, &missing(needed)),
            (None, Some(needed.to_owned()))
        );
    }
    let longer = "a".repeat(MOST_NEEDED_BYTES + 1);
    for needed in [
        "",
        "Chat:write",
        "chat:write <x>",
        "chat write",
        longer.as_str(),
    ] {
        assert_eq!(
            worded_as(&slack, &missing(needed)),
            (None, None),
            "{needed}"
        );
    }
    assert_eq!(
        worded_as(&slack_hook, &answer(403, &[], r#"{"needed":"chat:write"}"#)),
        (None, None)
    );
    let [.., discord, _, _, _] = targets();
    assert_eq!(
        worded_as(
            &discord,
            &answer(403, &[], r#"{"message":"x","needed":"chat:write"}"#)
        ),
        (Some("x".to_owned()), None)
    );
}

mod landed;
mod relay;
mod threaded;
mod unusual;

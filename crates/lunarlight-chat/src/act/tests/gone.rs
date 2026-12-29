//! What a deletion is told of a message that is not there, and what it is
//! told where nobody says so.

use super::*;

/// The status `404` with `body`.
fn missing(body: &str) -> Response {
    answer(404, &[], body.to_owned())
}

/// What `target` is told of a deletion answered `response`: done, or the
/// kind of its refusal.
fn told(target: &Target, response: &Response) -> Result<(), Kind> {
    target
        .read_act(Act::Delete, response)
        .map_err(|error| error.reason())
}

/// Every act but a deletion is told `response` as a refusal.
fn only_a_deletion(target: &Target, response: &Response) {
    for act in Act::ALL.into_iter().filter(|act| *act != Act::Delete) {
        let error = target.read_act(act, response).unwrap_err();
        assert_eq!(error.status(), Some(response.status), "{act:?}");
    }
}

#[test]
fn a_message_is_gone_with_the_channel_or_the_conversation_it_was_in() {
    let channel = missing(r#"{"message":"Unknown Channel","code":10003}"#);
    let conversation = missing(r#"{"error":{"code":"ConversationNotFound","message":"x"}}"#);
    let hook = discord_hook("https://discord.com/api/webhooks/1/abc");
    for (target, response) in [
        (discord(), &channel),
        (hook, &channel),
        (teams(), &conversation),
    ] {
        assert_eq!(told(&target, response), Ok(()));
        only_a_deletion(&target, response);
    }
    // The same code under another status is no conversation that is not
    // there.
    let body = r#"{"error":{"code":"ConversationNotFound","message":"x"}}"#;
    assert_eq!(told(&teams(), &answer(403, &[], body)), Err(Kind::Gone));
}

#[test]
fn what_says_nothing_of_the_message_is_a_refusal() {
    // A webhook that is gone leaves what it posted.
    let hook = discord_hook("https://discord.com/api/webhooks/1/abc");
    let unknown = missing(r#"{"message":"Unknown Webhook","code":10015}"#);
    assert_eq!(told(&hook, &unknown), Err(Kind::Gone));
    assert_eq!(told(&discord(), &unknown), Err(Kind::Gone));
    // A bot taken out of a conversation, or blocked in it, whatever the
    // status.
    for code in ["BotNotInConversationRoster", "ConversationBlockedByUser"] {
        let body = format!(r#"{{"error":{{"code":"{code}","message":"x"}}}}"#);
        for status in [403, 404] {
            let response = answer(status, &[], body.clone());
            assert_eq!(told(&teams(), &response), Err(Kind::Gone), "{code}");
        }
    }
}

#[test]
fn a_404_that_is_not_told_to_be_the_vendor_s_own_word_is_a_refusal() {
    for body in [
        "",
        "<html>404 Not Found</html>",
        "{}",
        r#"{"message":"404: Not Found","code":0}"#,
        r#"{"message":"Unknown Channel","code":"10003"}"#,
    ] {
        let read = told(&discord(), &missing(body));
        assert_eq!(read, Err(Kind::Refused), "{body}");
    }
    for body in [
        "",
        "<html>404 Not Found</html>",
        "{}",
        r#"{"error":"Not found"}"#,
        r#"{"errcode":"M_UNRECOGNIZED","error":"Unrecognized request"}"#,
    ] {
        let read = told(&matrix(), &missing(body));
        assert_eq!(read, Err(Kind::Refused), "{body}");
    }
    // A webhook's own `404` with no code says the webhook is gone.
    let hook = discord_hook("https://discord.com/api/webhooks/1/abc");
    assert_eq!(told(&hook, &missing("")), Err(Kind::Gone));
}

#[test]
fn a_matrix_event_is_gone_where_the_code_or_the_status_it_defers_to_says_so() {
    let coded = |status: u16, code: &str| {
        let body = format!(r#"{{"errcode":"{code}","error":"x"}}"#);
        answer(status, &[], body)
    };
    for code in ["M_NOT_FOUND", "M_UNKNOWN"] {
        assert_eq!(told(&matrix(), &coded(404, code)), Ok(()), "{code}");
        only_a_deletion(&matrix(), &coded(404, code));
    }
    assert_eq!(
        told(&matrix(), &coded(400, "M_UNKNOWN")),
        Err(Kind::Refused)
    );
}

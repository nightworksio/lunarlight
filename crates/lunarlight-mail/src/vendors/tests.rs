use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use jiff::Timestamp;
use lunarlight_http::{IdempotencyKey, Method, Request};
use serde_json::{Value, json};

use super::*;
use crate::{Attachment, Mailbox, MessageId, Recipients};

fn mailbox(text: &str) -> Mailbox {
    Mailbox::parse_utf8(text).unwrap()
}

fn mailboxes(texts: &[&str]) -> Vec<Mailbox> {
    texts.iter().map(|text| mailbox(text)).collect()
}

/// A message to `to`, `cc` and `bcc`, from a named sender, with a subject
/// and a plain text.
fn letter(to: &[&str], cc: &[&str], bcc: &[&str]) -> Message {
    let recipients = Recipients::new(mailboxes(to), mailboxes(cc), mailboxes(bcc)).unwrap();
    Message::new(
        mailbox("Releases <releases@example.org>"),
        recipients,
        MessageId::new("1a2b3c", "example.org").unwrap(),
        "2026-12-09T10:00:00Z".parse::<Timestamp>().unwrap(),
    )
    .subject("Version 2.0 is out")
    .text("Read all about it.")
}

fn message() -> Message {
    letter(
        &["Team <team@example.org>", "ops@example.org"],
        &["lead@example.org"],
        &["hidden@example.org"],
    )
}

fn key() -> Secret<String> {
    Secret::named("PROVIDER_KEY", "k3y-value".to_owned())
}

fn header(request: &Request, name: &str) -> Option<String> {
    request
        .headers
        .get(name)
        .map(|value| value.expose().as_str().to_owned())
}

fn body(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

fn text(request: &Request) -> String {
    String::from_utf8(request.body.clone()).unwrap()
}

fn refused(result: Result<Request, Error>) -> (Kind, Option<(usize, usize)>) {
    let error = result.unwrap_err();
    (error.reason(), error.sizes())
}

fn sent(api: &Api, message: &Message) -> Request {
    api.request(message, &Extras::new()).unwrap()
}

#[test]
fn each_provider_is_reached_at_its_own_base_and_another_only_where_it_is_https() {
    assert_eq!(Api::postmark(key()).unwrap().base(), POSTMARK_API);
    assert_eq!(Api::resend(key()).unwrap().base(), RESEND_API);
    assert_eq!(
        Api::mailgun("mg.example.org", &key()).unwrap().base(),
        MAILGUN_API
    );
    assert_eq!(
        Api::graph("u@example.org", key()).unwrap().base(),
        GRAPH_API
    );
    assert_eq!(Api::graph_me(key()).unwrap().provider(), Provider::Graph);
    assert_eq!(
        Api::gmail("u@example.org", key()).unwrap().base(),
        GMAIL_API
    );
    assert_eq!(Api::gmail_me(key()).unwrap().provider(), Provider::Gmail);
    let ses = Api::ses("https://email.eu-west-1.amazonaws.com/").unwrap();
    assert_eq!(ses.base(), "https://email.eu-west-1.amazonaws.com");
    assert_eq!(ses.provider(), Provider::Ses);
    let eu = Api::mailgun("mg.example.org", &key())
        .unwrap()
        .at(MAILGUN_EU_API)
        .unwrap();
    assert_eq!(eu.base(), MAILGUN_EU_API);
    assert_eq!(
        Api::resend(key())
            .unwrap()
            .at("http://localhost:8025")
            .unwrap()
            .base(),
        "http://localhost:8025"
    );
    for base in [
        "http://mail.example",
        "https://mail.example/?q",
        "ftp://mail.example",
        "",
    ] {
        let error = Api::postmark(key()).unwrap().at(base).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BadUrl, Provider::Postmark)
        );
        assert_eq!(Api::ses(base).unwrap_err().reason(), Kind::BadUrl);
    }
}

#[test]
fn a_domain_or_a_user_that_no_path_holds_is_refused() {
    for domain in ["", "mg example.org", "mg/example.org", "-mg.example.org"] {
        let error = Api::mailgun(domain, &key()).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BadDomain, Provider::Mailgun)
        );
    }
    for user in ["", ".", ".."] {
        let error = Api::graph(user, key()).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BadUser, Provider::Graph)
        );
        let error = Api::gmail(user, key()).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BadUser, Provider::Gmail)
        );
    }
}

#[test]
fn no_credential_is_shown_by_an_api_or_its_request() {
    let apis = [
        Api::postmark(key()).unwrap(),
        Api::resend(key()).unwrap(),
        Api::mailgun("mg.example.org", &key()).unwrap(),
        Api::graph_me(key()).unwrap(),
        Api::gmail_me(key()).unwrap(),
    ];
    for api in apis {
        let request = sent(&api, &message().bcc_written());
        for shown in [
            format!("{api:?}"),
            format!("{request:?}"),
            request.to_string(),
        ] {
            assert!(!shown.contains("k3y-value"), "{shown}");
            assert!(
                !shown.contains(&STANDARD.encode("api:k3y-value")),
                "{shown}"
            );
        }
    }
}

#[test]
fn postmark_is_sent_the_parts_its_token_by_name_and_no_empty_field() {
    let request = sent(
        &Api::postmark(key()).unwrap().identified("acme/1"),
        &message(),
    );
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://api.postmarkapp.com/email"
    );
    assert_eq!(request.most, MOST_ANSWER_BYTES);
    assert_eq!(
        header(&request, "X-Postmark-Server-Token").as_deref(),
        Some("k3y-value")
    );
    assert_eq!(
        request
            .headers
            .get("X-Postmark-Server-Token")
            .unwrap()
            .redacted(),
        "[REDACTED:PROVIDER_KEY]"
    );
    assert_eq!(
        header(&request, "Accept").as_deref(),
        Some("application/json")
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/json")
    );
    assert_eq!(header(&request, "User-Agent").as_deref(), Some("acme/1"));
    assert_eq!(header(&request, "Authorization"), None);
    assert!(!request.repeats());
    assert_eq!(
        body(&request),
        json!({
            "From": "\"Releases\" <releases@example.org>",
            "To": "\"Team\" <team@example.org>, ops@example.org",
            "Cc": "lead@example.org",
            "Bcc": "hidden@example.org",
            "Subject": "Version 2.0 is out",
            "TextBody": "Read all about it.",
        })
    );
    let alone = sent(
        &Api::postmark(key()).unwrap(),
        &letter(&["ops@example.org"], &[], &[]),
    );
    assert_eq!(header(&alone, "User-Agent"), None);
    let alone = body(&alone);
    assert_eq!((alone.get("Cc"), alone.get("Bcc")), (None, None));
}

#[test]
fn postmark_is_sent_the_html_the_reply_to_the_threading_fields_and_what_is_asked() {
    let written = message()
        .html("<p>Read <img src=\"cid:logo@example.org\"></p>")
        .text("")
        .reply_to(mailbox("replies@example.org"))
        .in_reply_to(
            MessageId::new("parent", "example.org").unwrap(),
            vec![MessageId::new("first", "example.org").unwrap()],
        )
        .field("Auto-Submitted", "auto-generated")
        .unwrap()
        .attach(Attachment::new("notes.txt", "text/plain", b"notes".to_vec()).unwrap())
        .unwrap()
        .attach(
            Attachment::new("logo.png", "image/png", vec![0, 1, 2])
                .unwrap()
                .inline("logo@example.org")
                .unwrap(),
        )
        .unwrap();
    let api = Api::postmark(key())
        .unwrap()
        .stream("broadcast")
        .tracking(false);
    let extras = Extras::new()
        .tag("release")
        .metadata("client-id", "12345")
        .metadata("color", "");
    let request = body(&api.request(&written, &extras).unwrap());
    assert_eq!(
        request,
        json!({
            "From": "\"Releases\" <releases@example.org>",
            "To": "\"Team\" <team@example.org>, ops@example.org",
            "Cc": "lead@example.org",
            "Bcc": "hidden@example.org",
            "Subject": "Version 2.0 is out",
            "Tag": "release",
            "HtmlBody": "<p>Read <img src=\"cid:logo@example.org\"></p>",
            "ReplyTo": "replies@example.org",
            "Headers": [
                { "Name": "In-Reply-To", "Value": "<parent@example.org>" },
                { "Name": "References", "Value": "<first@example.org> <parent@example.org>" },
                { "Name": "Auto-Submitted", "Value": "auto-generated" },
            ],
            "TrackOpens": false,
            "TrackLinks": "None",
            "Attachments": [
                { "Name": "notes.txt", "Content": "bm90ZXM=", "ContentType": "text/plain" },
                {
                    "Name": "logo.png",
                    "Content": "AAEC",
                    "ContentType": "image/png",
                    "ContentID": "cid:logo@example.org",
                },
            ],
            "Metadata": { "client-id": "12345", "color": "" },
            "MessageStream": "broadcast",
        })
    );
    let tracked = Api::postmark(key()).unwrap().tracking(true);
    let tracked = body(&sent(&tracked, &message()));
    assert_eq!(
        (&tracked["TrackOpens"], &tracked["TrackLinks"]),
        (&json!(true), &json!("HtmlAndText"))
    );
}

#[test]
fn postmark_takes_fifty_recipients_one_tag_and_ten_short_metadata_entries() {
    let api = Api::postmark(key()).unwrap();
    let addresses: Vec<String> = (0..51).map(|at| format!("r{at}@example.org")).collect();
    let listed: Vec<&str> = addresses.iter().map(String::as_str).collect();
    assert!(
        api.request(
            &letter(&listed[..30], &listed[30..49], &listed[49..50]),
            &Extras::new()
        )
        .is_ok()
    );
    assert_eq!(
        refused(api.request(
            &letter(&listed[..30], &listed[30..50], &listed[50..]),
            &Extras::new()
        )),
        (Kind::TooManyRecipients, Some((51, 50)))
    );
    let fine = |extras: &Extras| api.request(&message(), extras).is_ok();
    assert!(fine(&Extras::new().tag(&"t".repeat(1000))));
    let ten = (0..10).fold(Extras::new(), |extras, at| {
        extras.metadata(&format!("k{at}"), "v")
    });
    assert!(fine(&ten));
    assert!(fine(
        &Extras::new().metadata(&"k".repeat(20), &"é".repeat(80))
    ));
    for extras in [
        Extras::new().tag("a").tag("b"),
        Extras::new().tag(&"t".repeat(1001)),
        Extras::new().tag(""),
        Extras::new().tag("a\nb"),
        ten.metadata("k10", "v"),
        Extras::new().metadata(&"k".repeat(21), "v"),
        Extras::new().metadata("k", &"v".repeat(81)),
        Extras::new().metadata("", "v"),
        Extras::new().metadata("k", "a\tb"),
        Extras::new()
            .metadata("Color", "blue")
            .metadata("color", "red"),
    ] {
        assert_eq!(
            refused(api.request(&message(), &extras)),
            (Kind::BadTag, None),
            "{extras:?}"
        );
    }
}

#[test]
fn resend_is_sent_lists_its_metadata_as_tags_and_its_key_once() {
    let written = message()
        .html("<p>Read</p>")
        .reply_to(mailbox("Replies <replies@example.org>"))
        .attach(
            Attachment::new("logo.png", "image/png", vec![0, 1, 2])
                .unwrap()
                .inline("logo@example.org")
                .unwrap(),
        )
        .unwrap();
    let idempotency = IdempotencyKey::new("release-2.0").unwrap();
    let extras = Extras::new()
        .metadata("category", "release")
        .idempotent(&idempotency);
    let request = Api::resend(key())
        .unwrap()
        .request(&written, &extras)
        .unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://api.resend.com/emails"
    );
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Bearer k3y-value")
    );
    assert_eq!(
        header(&request, "Idempotency-Key").as_deref(),
        Some("release-2.0")
    );
    assert!(request.repeats());
    assert_eq!(
        body(&request),
        json!({
            "from": "\"Releases\" <releases@example.org>",
            "to": ["\"Team\" <team@example.org>", "ops@example.org"],
            "subject": "Version 2.0 is out",
            "bcc": ["hidden@example.org"],
            "cc": ["lead@example.org"],
            "reply_to": "\"Replies\" <replies@example.org>",
            "html": "<p>Read</p>",
            "text": "Read all about it.",
            "attachments": [{
                "filename": "logo.png",
                "content": "AAEC",
                "content_type": "image/png",
                "content_id": "logo@example.org",
            }],
            "tags": [{ "name": "category", "value": "release" }],
        })
    );
    let bare = Api::resend(key())
        .unwrap()
        .request(
            &letter(&["ops@example.org"], &[], &[]).text(""),
            &Extras::new(),
        )
        .unwrap();
    assert_eq!(header(&bare, "Idempotency-Key"), None);
    assert!(!bare.repeats());
    assert_eq!(
        body(&bare),
        json!({
            "from": "\"Releases\" <releases@example.org>",
            "to": ["ops@example.org"],
            "subject": "Version 2.0 is out",
            "text": "",
        })
    );
}

#[test]
fn a_name_stays_one_quoted_string_and_never_names_another_recipient() {
    let written = letter(&["\"Ops, Team\" <team@example.org>"], &[], &[]);
    let postmark = body(&sent(&Api::postmark(key()).unwrap(), &written));
    assert_eq!(postmark["To"], json!("\"Ops, Team\" <team@example.org>"));
    let resend = body(&sent(&Api::resend(key()).unwrap(), &written));
    assert_eq!(resend["to"], json!(["\"Ops, Team\" <team@example.org>"]));
    // No name that could close the quoted string or stand for an address
    // reaches a request: the mailbox is refused first.
    for text in [
        "\"Ops \\\" <other@example.com>\" <team@example.org>",
        "Ops <other@example.com> <team@example.org>",
        "Ops \\ Team <team@example.org>",
    ] {
        assert!(Mailbox::parse_utf8(text).is_err(), "{text}");
    }
    let quoted = Mailbox::new(
        Some("Ops\" <other@example.com>"),
        mailbox("team@example.org").address().clone(),
    );
    assert_eq!(quoted.unwrap_err().reason(), crate::Kind::BadName);
}

#[test]
fn resend_takes_fifty_addresses_in_to_whatever_its_copies() {
    let addresses: Vec<String> = (0..51).map(|at| format!("r{at}@example.org")).collect();
    let listed: Vec<&str> = addresses.iter().map(String::as_str).collect();
    let api = Api::resend(key()).unwrap();
    assert!(
        api.request(&letter(&listed[..50], &listed[50..], &[]), &Extras::new())
            .is_ok()
    );
    assert_eq!(
        refused(api.request(&letter(&listed, &[], &[]), &Extras::new())),
        (Kind::TooManyRecipients, Some((51, 50)))
    );
}

#[test]
fn a_named_tag_is_letters_digits_underscores_and_dashes_each_name_once() {
    for api in [
        Api::resend(key()).unwrap(),
        Api::ses("https://email.eu-west-1.amazonaws.com").unwrap(),
    ] {
        let fine = |extras: &Extras| api.request(&message().bcc_written(), extras).is_ok();
        assert!(fine(
            &Extras::new().metadata(&"N_-9".repeat(64), &"v".repeat(256))
        ));
        assert!(fine(&Extras::new().metadata("a", "").metadata("A", "b")));
        for extras in [
            Extras::new().metadata(&"n".repeat(257), "v"),
            Extras::new().metadata("n", &"v".repeat(257)),
            Extras::new().metadata("", "v"),
            Extras::new().metadata("a b", "v"),
            Extras::new().metadata("n", "a.b"),
            Extras::new().metadata("n", "é"),
            Extras::new().metadata("n", "1").metadata("n", "2"),
        ] {
            let error = api.request(&message(), &extras).unwrap_err();
            assert_eq!(
                (error.reason(), error.provider()),
                (Kind::BadTag, api.provider()),
                "{extras:?}"
            );
        }
    }
}

/// The fields of a form, by name and value, and the message it carries.
fn form(text: &str) -> (Vec<(String, String)>, String) {
    let parts: Vec<&str> = text
        .strip_suffix("\r\n--=_form:--\r\n")
        .unwrap()
        .split("--=_form:\r\n")
        .skip(1)
        .collect();
    let (last, fields) = parts.split_last().unwrap();
    let fields = fields
        .iter()
        .map(|part| {
            let (head, value) = part.split_once("\r\n\r\n").unwrap();
            let name = head
                .strip_prefix("Content-Disposition: form-data; name=\"")
                .unwrap()
                .strip_suffix('"')
                .unwrap();
            (
                name.to_owned(),
                value.strip_suffix("\r\n").unwrap().to_owned(),
            )
        })
        .collect();
    let message = last
        .strip_prefix(
            "Content-Disposition: form-data; name=\"message\"; filename=\"message.mime\"\r\n\
             Content-Type: message/rfc822\r\n\r\n",
        )
        .unwrap();
    (fields, message.to_owned())
}

#[test]
fn mailgun_is_sent_the_message_whole_with_every_recipient_beside_it() {
    let api = Api::mailgun("mg.example.org", &key())
        .unwrap()
        .tracking(false)
        .requiring_tls();
    let extras = Extras::new().tag("release").metadata("user-id", "123");
    let request = api.request(&message(), &extras).unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://api.mailgun.net/v3/mg.example.org/messages.mime"
    );
    assert_eq!(
        header(&request, "Authorization"),
        Some(format!("Basic {}", STANDARD.encode("api:k3y-value")))
    );
    assert_eq!(
        request.headers.get("Authorization").unwrap().redacted(),
        "Basic [REDACTED:PROVIDER_KEY]"
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("multipart/form-data; boundary=\"=_form:\"")
    );
    let (fields, mime) = form(&text(&request));
    let named = |name: &str, value: &str| (name.to_owned(), value.to_owned());
    assert_eq!(
        fields,
        [
            named("to", "team@example.org"),
            named("to", "ops@example.org"),
            named("to", "lead@example.org"),
            named("to", "hidden@example.org"),
            named("o:tag", "release"),
            named("v:user-id", "123"),
            named("o:tracking-clicks", "no"),
            named("o:tracking-opens", "no"),
            named("o:require-tls", "yes"),
        ]
    );
    assert_eq!(mime, message().written(MOST_MAILGUN_BYTES).unwrap().text());
    assert!(!mime.contains("hidden@example.org"));
    let tracked = Api::mailgun("mg.example.org", &key())
        .unwrap()
        .tracking(true);
    let (fields, _) = form(&text(&sent(&tracked, &message())));
    assert!(fields.contains(&named("o:tracking-opens", "yes")));
    let unnamed_key = Api::mailgun("mg.example.org", &Secret::new("k".to_owned())).unwrap();
    let request = sent(&unnamed_key, &message());
    assert_eq!(
        request.headers.get("Authorization").unwrap().redacted(),
        "Basic [REDACTED]"
    );
}

#[test]
fn a_mailgun_key_http_basic_cannot_carry_is_refused_when_it_is_given() {
    for key in ["k3y\nvalue", "k3y\u{7f}", "\tk3y"] {
        let refused = Api::mailgun("mg.example.org", &Secret::new(key.to_owned())).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.provider()),
            (Kind::BadCredentials, Provider::Mailgun),
            "{key:?}"
        );
    }
    // A domain that is no host is refused first, as it is the caller's
    // own text and no secret.
    let both = Api::mailgun("mg/example.org", &Secret::new("k\n".to_owned())).unwrap_err();
    assert_eq!(both.reason(), Kind::BadDomain);
}

#[test]
fn a_token_a_header_cannot_carry_as_it_is_is_refused_when_it_is_given() {
    for token in [
        "t0ken\n",
        "t0ken\r\nX-Other: 1",
        " t0ken",
        "t0ken ",
        "",
        "t\u{f6}ken",
    ] {
        let secret = || Secret::new(token.to_owned());
        for (refused, provider) in [
            (Api::postmark(secret()).unwrap_err(), Provider::Postmark),
            (Api::resend(secret()).unwrap_err(), Provider::Resend),
            (Api::graph_me(secret()).unwrap_err(), Provider::Graph),
            (
                Api::graph("u@example.org", secret()).unwrap_err(),
                Provider::Graph,
            ),
            (Api::gmail_me(secret()).unwrap_err(), Provider::Gmail),
            (
                Api::gmail("u@example.org", secret()).unwrap_err(),
                Provider::Gmail,
            ),
        ] {
            assert_eq!(
                (refused.reason(), refused.provider()),
                (Kind::BadCredentials, provider),
                "{token:?}"
            );
        }
    }
    // A user that names no mailbox is refused first, as it is the caller's
    // own text and no secret.
    let both = Api::graph("..", Secret::new("t\n".to_owned())).unwrap_err();
    assert_eq!(both.reason(), Kind::BadUser);
    let both = Api::gmail("..", Secret::new("t\n".to_owned())).unwrap_err();
    assert_eq!(both.reason(), Kind::BadUser);
}

#[test]
fn mailgun_takes_an_address_beyond_ascii_three_tags_and_its_options_within_sixteen_kib() {
    let api = Api::mailgun("mg.example.org", &key()).unwrap();
    assert!(
        api.request(&letter(&["jöran@example.org"], &[], &[]), &Extras::new())
            .is_ok()
    );
    let fine = |extras: &Extras| api.request(&message(), extras).is_ok();
    assert!(fine(
        &Extras::new().tag("a").tag("b").tag(&"c d~".repeat(32))
    ));
    // Each option is counted by its name and its value: `v:` and a key of
    // one byte, and the rest of the 16 KiB in its value.
    assert!(fine(
        &Extras::new().metadata("k", &"v".repeat(16 * 1024 - 3))
    ));
    // A dash or two that do not start the line, and a boundary of another
    // form, are no boundary of this one.
    assert!(fine(
        &Extras::new()
            .tag("-release")
            .tag("a--b")
            .tag("=_form")
            .metadata("k", "-")
            .metadata("j", "x--y")
    ));
    for extras in [
        Extras::new().tag("a").tag("b").tag("c").tag("d"),
        Extras::new().tag(&"t".repeat(129)),
        Extras::new().tag(""),
        Extras::new().tag("é"),
        Extras::new().tag("a\tb"),
        Extras::new().tag("Release").tag("release"),
        Extras::new().metadata("", "v"),
        Extras::new().metadata("a\"b", "v"),
        Extras::new().metadata("k", "a\r\nb"),
        Extras::new().metadata("k", "1").metadata("k", "2"),
        Extras::new().metadata("k", &"v".repeat(16 * 1024 - 2)),
        Extras::new().tag("--=_form:--"),
        Extras::new().tag("--"),
        Extras::new().tag("--release"),
        Extras::new().tag("a=_form:"),
        Extras::new().metadata("k", "--=_form:--"),
        Extras::new().metadata("k", "--"),
        Extras::new().metadata("k", "x =_form: y"),
    ] {
        let error = api.request(&message(), &extras).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BadTag, Provider::Mailgun),
            "{extras:?}"
        );
    }
}

/// No address starts a line of the form with its delimiter, which holds a
/// `:` that no address holds, however much of it an address spells.
#[test]
fn no_recipient_s_line_is_read_as_the_form_s_delimiter() {
    let api = Api::mailgun("mg.example.org", &key()).unwrap();
    let to = ["--=_form--@example.org", "--=_form.x@example.org"];
    let request = api.request(&letter(&to, &[], &[]), &Extras::new()).unwrap();
    let text = text(&request);
    let delimiters = text
        .split("\r\n")
        .filter(|line| line.starts_with("--=_form:"))
        .count();
    // One before each address, one before the message, and the last.
    assert_eq!(delimiters, 4, "{text}");
    let (fields, _) = form(&text);
    let named: Vec<&str> = fields.iter().map(|(_, value)| value.as_str()).collect();
    assert_eq!(named, to);
}

/// A field of the caller's own is written as it is named, so one named
/// `--=_form` with nothing in it is a line that is the form's delimiter,
/// and one that holds the boundary anywhere is one a lax reader finds it
/// in: each is refused, and a field that only comes near is sent.
#[test]
fn no_field_of_the_caller_s_own_is_read_as_the_form_s_delimiter() {
    let api = Api::mailgun("mg.example.org", &key()).unwrap();
    let plain = || letter(&["ops@example.org"], &[], &[]);
    let delimiter = plain().field("--=_form", "").unwrap();
    assert!(
        delimiter
            .written(usize::MAX)
            .unwrap()
            .text()
            .contains("\r\n--=_form:\r\n")
    );
    for written in [
        delimiter,
        plain().field("X-Note", "see =_form: here").unwrap(),
        plain().subject("--=_form:--"),
    ] {
        let error = api.request(&written, &Extras::new()).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::HoldsBoundary, Provider::Mailgun)
        );
    }
    for near in [
        plain().field("--=_form-x", "").unwrap(),
        plain().field("X-Note", "=_form -- =_form").unwrap(),
    ] {
        assert!(api.request(&near, &Extras::new()).is_ok());
    }
}

#[test]
fn graph_is_sent_the_message_whole_in_base64_from_its_user_or_from_me() {
    let written = message().bcc_written();
    let request = sent(
        &Api::graph("releases@example.org", key()).unwrap(),
        &written,
    );
    assert_eq!(
        request.url.expose().as_str(),
        "https://graph.microsoft.com/v1.0/users/releases%40example.org/sendMail"
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("text/plain")
    );
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Bearer k3y-value")
    );
    let mime = written.written(MOST_GRAPH_BYTES).unwrap();
    assert_eq!(text(&request), STANDARD.encode(mime.text()));
    assert!(mime.text().contains("\r\nBcc: <hidden@example.org>\r\n"));
    let me = sent(
        &Api::graph_me(key()).unwrap().tracking(false),
        &letter(&["ops@example.org"], &[], &[]),
    );
    assert_eq!(
        me.url.expose().as_str(),
        "https://graph.microsoft.com/v1.0/me/sendMail"
    );
}

#[test]
fn gmail_is_sent_the_message_whole_as_an_upload_from_its_user_or_from_me() {
    let written = message().bcc_written();
    let request = sent(
        &Api::gmail("releases@example.org", key()).unwrap(),
        &written,
    );
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://gmail.googleapis.com/upload/gmail/v1/users/releases%40example.org/messages/send?uploadType=media"
    );
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("message/rfc822")
    );
    assert_eq!(
        header(&request, "Authorization").as_deref(),
        Some("Bearer k3y-value")
    );
    let mime = written.written(MOST_GMAIL_BYTES).unwrap();
    assert_eq!(text(&request), mime.text());
    assert!(mime.text().contains("\r\nBcc: <hidden@example.org>\r\n"));
    assert!(!request.repeatable);
    let me = sent(
        &Api::gmail_me(key())
            .unwrap()
            .tracking(false)
            .identified("acme/1"),
        &letter(&["ops@example.org"], &[], &[]),
    );
    assert_eq!(
        me.url.expose().as_str(),
        "https://gmail.googleapis.com/upload/gmail/v1/users/me/messages/send?uploadType=media"
    );
    assert_eq!(header(&me, "User-Agent").as_deref(), Some("acme/1"));
    let local = Api::gmail_me(key())
        .unwrap()
        .at("http://127.0.0.1:8025/")
        .unwrap();
    assert_eq!(
        sent(&local, &letter(&["ops@example.org"], &[], &[]))
            .url
            .expose()
            .as_str(),
        "http://127.0.0.1:8025/upload/gmail/v1/users/me/messages/send?uploadType=media"
    );
}

#[test]
fn graph_and_gmail_send_no_blind_copy_their_message_does_not_write() {
    for api in [Api::graph_me(key()).unwrap(), Api::gmail_me(key()).unwrap()] {
        let error = api.request(&message(), &Extras::new()).unwrap_err();
        assert_eq!(
            (error.reason(), error.provider()),
            (Kind::BlindUnwritten, api.provider())
        );
    }
}

#[test]
fn ses_is_sent_the_message_whole_and_its_recipients_beside_it_unsigned() {
    let api = Api::ses("https://email.eu-west-1.amazonaws.com")
        .unwrap()
        .configuration_set("transactional")
        .tracking(false);
    let extras = Extras::new().metadata("campaign", "release-2");
    let request = api.request(&message(), &extras).unwrap();
    assert_eq!(
        request.url.expose().as_str(),
        "https://email.eu-west-1.amazonaws.com/v2/email/outbound-emails"
    );
    assert_eq!(header(&request, "Authorization"), None);
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/json")
    );
    let mime = message().written(MOST_SES_BYTES).unwrap();
    assert!(!mime.text().contains("hidden@example.org"));
    assert_eq!(
        body(&request),
        json!({
            "FromEmailAddress": "releases@example.org",
            "Destination": {
                "ToAddresses": ["team@example.org", "ops@example.org"],
                "CcAddresses": ["lead@example.org"],
                "BccAddresses": ["hidden@example.org"],
            },
            "Content": { "Raw": { "Data": STANDARD.encode(mime.text()) } },
            "ConfigurationSetName": "transactional",
            "EmailTags": [{ "Name": "campaign", "Value": "release-2" }],
            "ConfigurationOverrides": {
                "Tracking": { "ClickTrackingEnabled": "DISABLED", "OpenTrackingEnabled": "DISABLED" },
            },
        })
    );
    let tracked = Api::ses("https://email.eu-west-1.amazonaws.com")
        .unwrap()
        .tracking(true);
    let tracked = body(&sent(&tracked, &letter(&["ops@example.org"], &[], &[])));
    assert_eq!(
        tracked["ConfigurationOverrides"]["Tracking"]["OpenTrackingEnabled"],
        json!("ENABLED")
    );
    assert_eq!(
        tracked["Destination"],
        json!({ "ToAddresses": ["ops@example.org"] })
    );
    assert_eq!(
        (
            tracked.get("ConfigurationSetName"),
            tracked.get("EmailTags")
        ),
        (None, None)
    );
}

#[test]
fn ses_takes_fifty_recipients() {
    let addresses: Vec<String> = (0..51).map(|at| format!("r{at}@example.org")).collect();
    let listed: Vec<&str> = addresses.iter().map(String::as_str).collect();
    let api = Api::ses("https://email.eu-west-1.amazonaws.com").unwrap();
    assert!(
        api.request(&letter(&listed[..49], &[], &listed[49..50]), &Extras::new())
            .is_ok()
    );
    assert_eq!(
        refused(api.request(&letter(&listed[..50], &[], &listed[50..]), &Extras::new())),
        (Kind::TooManyRecipients, Some((51, 50)))
    );
}

#[test]
fn an_address_beyond_ascii_goes_through_mailgun_alone() {
    let apis = [
        Api::postmark(key()).unwrap(),
        Api::resend(key()).unwrap(),
        Api::graph_me(key()).unwrap(),
        Api::gmail_me(key()).unwrap(),
        Api::ses("https://email.eu-west-1.amazonaws.com").unwrap(),
    ];
    let from = Message::new(
        mailbox("jöran@example.org"),
        Recipients::new(mailboxes(&["ops@example.org"]), vec![], vec![]).unwrap(),
        MessageId::new("1", "example.org").unwrap(),
        Timestamp::UNIX_EPOCH,
    );
    for api in apis {
        for written in [
            letter(&["jöran@example.org"], &[], &[]),
            letter(&["ops@example.org"], &["jöran@example.org"], &[]),
            letter(&["ops@example.org"], &[], &[]).reply_to(mailbox("jöran@example.org")),
            from.clone(),
        ] {
            assert_eq!(
                refused(api.request(&written, &Extras::new())),
                (Kind::AsciiOnly, None)
            );
        }
    }
}

#[test]
fn what_a_provider_does_not_take_is_refused_rather_than_left_out() {
    let ses = || Api::ses("https://email.eu-west-1.amazonaws.com").unwrap();
    let mailgun = || Api::mailgun("mg.example.org", &key()).unwrap();
    let key = IdempotencyKey::new("k").unwrap();
    let cases: Vec<(Api, Extras)> = vec![
        (Api::resend(self::key()).unwrap(), Extras::new().tag("t")),
        (Api::graph_me(self::key()).unwrap(), Extras::new().tag("t")),
        (ses(), Extras::new().tag("t")),
        (
            Api::graph_me(self::key()).unwrap(),
            Extras::new().metadata("k", "v"),
        ),
        (
            Api::postmark(self::key()).unwrap(),
            Extras::new().idempotent(&key),
        ),
        (mailgun(), Extras::new().idempotent(&key)),
        (Api::resend(self::key()).unwrap().stream("s"), Extras::new()),
        (ses().stream("s"), Extras::new()),
        (
            Api::postmark(self::key()).unwrap().configuration_set("c"),
            Extras::new(),
        ),
        (
            Api::postmark(self::key()).unwrap().requiring_tls(),
            Extras::new(),
        ),
        (
            Api::resend(self::key()).unwrap().tracking(false),
            Extras::new(),
        ),
        (
            Api::resend(self::key()).unwrap().tracking(true),
            Extras::new(),
        ),
        (
            Api::graph_me(self::key()).unwrap().tracking(true),
            Extras::new(),
        ),
        (Api::gmail_me(self::key()).unwrap(), Extras::new().tag("t")),
        (
            Api::gmail_me(self::key()).unwrap(),
            Extras::new().metadata("k", "v"),
        ),
        (
            Api::gmail_me(self::key()).unwrap(),
            Extras::new().idempotent(&key),
        ),
        (
            Api::gmail_me(self::key()).unwrap().tracking(true),
            Extras::new(),
        ),
        (
            Api::gmail_me(self::key()).unwrap().stream("s"),
            Extras::new(),
        ),
        (
            Api::gmail_me(self::key()).unwrap().configuration_set("c"),
            Extras::new(),
        ),
        (
            Api::gmail_me(self::key()).unwrap().requiring_tls(),
            Extras::new(),
        ),
    ];
    for (api, extras) in cases {
        let error = api
            .request(&letter(&["ops@example.org"], &[], &[]), &extras)
            .unwrap_err();
        assert_eq!(error.reason(), Kind::Unsupported, "{api:?} {extras:?}");
    }
}

#[test]
fn an_inline_part_needs_html_through_every_provider() {
    let logo = Attachment::new("logo.png", "image/png", vec![1])
        .unwrap()
        .inline("logo@example.org")
        .unwrap();
    let written = letter(&["ops@example.org"], &[], &[]).attach(logo).unwrap();
    for api in [
        Api::postmark(key()).unwrap(),
        Api::resend(key()).unwrap(),
        Api::mailgun("mg.example.org", &key()).unwrap(),
        Api::graph_me(key()).unwrap(),
        Api::gmail_me(key()).unwrap(),
        Api::ses("https://email.eu-west-1.amazonaws.com").unwrap(),
    ] {
        assert_eq!(
            refused(api.request(&written, &Extras::new())),
            (Kind::InlineWithoutHtml, None)
        );
    }
}

#[test]
fn a_request_over_its_bound_is_refused_by_its_length_before_anything_is_encoded() {
    let written = letter(&["ops@example.org"], &[], &[])
        .attach(Attachment::new("data.bin", "application/octet-stream", vec![7; 3000]).unwrap())
        .unwrap();
    let length = Api::postmark(key())
        .unwrap()
        .request(&written, &Extras::new())
        .unwrap()
        .body
        .len();
    for api in [Api::postmark(key()).unwrap(), Api::resend(key()).unwrap()] {
        let length = api.request(&written, &Extras::new()).unwrap().body.len();
        assert!(
            api.clone()
                .most(length)
                .request(&written, &Extras::new())
                .is_ok()
        );
        assert_eq!(
            refused(api.most(length - 1).request(&written, &Extras::new())),
            (Kind::TooLarge, Some((length, length - 1)))
        );
    }
    assert!(length > 4000);
    let mime = written.written(usize::MAX).unwrap().text().len();
    for api in [
        Api::mailgun("mg.example.org", &key()).unwrap(),
        Api::graph_me(key()).unwrap(),
        Api::gmail_me(key()).unwrap(),
        Api::ses("https://email.eu-west-1.amazonaws.com").unwrap(),
    ] {
        assert!(
            api.clone()
                .most(mime)
                .request(&written, &Extras::new())
                .is_ok()
        );
        assert_eq!(
            refused(api.most(mime - 1).request(&written, &Extras::new())),
            (Kind::TooLarge, Some((mime, mime - 1)))
        );
    }
}

#[test]
fn each_provider_is_named_as_a_vector_and_as_its_documentation_names_it() {
    for (provider, name, shown) in [
        (Provider::Postmark, "postmark", "Postmark"),
        (Provider::Resend, "resend", "Resend"),
        (Provider::Mailgun, "mailgun", "Mailgun"),
        (Provider::Graph, "graph", "Microsoft Graph"),
        (Provider::Gmail, "gmail", "Gmail"),
        (Provider::Ses, "ses", "Amazon SES"),
    ] {
        assert_eq!(
            (provider.name(), provider.to_string().as_str()),
            (name, shown)
        );
        assert_eq!(provider.takes_utf8(), provider == Provider::Mailgun);
    }
}

#[cfg(test)]
mod answer;

//! Mailgun, which takes the message whole as a file of a form beside its
//! recipients: the form's fields, its options, and the delimiter no line of
//! the message or of a field may be read as.

use super::*;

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

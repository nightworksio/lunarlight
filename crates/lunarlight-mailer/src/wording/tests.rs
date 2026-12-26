use super::*;
use crate::testing::ADA;

const VERIFY_AT: &str = "https://notes.example/verify";
const RESET_AT: &str = "https://notes.example/account?do=reset";

/// The token the tests' links carry.
const TOKEN: &str = "t-4f9a";

/// How the tests word the link that verifies an address.
fn verifying() -> Template {
    Template::new("Verify your address", "Verify: {link}").html("<a href=\"{link}\">Verify</a>")
}

/// How the tests word the link that sets a new password.
fn resetting() -> Template {
    Template::new("Set a new password", "Reset: {link}").html("<a href=\"{link}\">Reset</a>")
}

/// How the tests word the mail to an address that is taken.
fn telling_taken() -> Template {
    Template::new(
        "Somebody asked",
        "An account was asked for by your address.",
    )
}

/// A wording of every notice.
fn wording() -> Wording {
    let wording = Wording::new().verify(VERIFY_AT, verifying()).unwrap();
    let wording = wording.reset(RESET_AT, resetting()).unwrap();
    wording.taken(telling_taken()).unwrap()
}

/// What every notice is written from.
fn worded() -> Worded {
    wording().whole().unwrap()
}

#[test]
fn the_link_that_verifies_is_the_callback_with_the_token_as_its_parameter() {
    assert_eq!(TOKEN_PARAMETER, "token");
    let mail = worded().linked("verify", ADA, TOKEN).unwrap();
    assert_eq!(mail.subject, "Verify your address");
    assert_eq!(mail.text, format!("Verify: {VERIFY_AT}?token={TOKEN}"));
    assert_eq!(
        mail.html,
        Some(format!("<a href=\"{VERIFY_AT}?token={TOKEN}\">Verify</a>"))
    );
    assert_eq!(mail.to.len(), 1);
    assert_eq!(mail.to[0].written(), ADA);
}

#[test]
fn a_callback_with_a_query_takes_the_token_after_it_escaped_in_the_html() {
    let mail = worded().linked("reset", ADA, TOKEN).unwrap();
    assert_eq!(mail.subject, "Set a new password");
    assert_eq!(mail.text, format!("Reset: {RESET_AT}&token={TOKEN}"));
    assert_eq!(
        mail.html,
        Some(format!(
            "<a href=\"{RESET_AT}&amp;token={TOKEN}\">Reset</a>"
        ))
    );
}

#[test]
fn an_address_that_is_taken_is_told_so_and_sent_no_link() {
    let mail = worded().plain("taken", ADA).unwrap();
    assert_eq!(mail.subject, "Somebody asked");
    assert_eq!(mail.text, "An account was asked for by your address.");
    assert_eq!(mail.html, None);
    assert_eq!(mail.to[0].written(), ADA);
}

#[test]
fn a_notice_to_no_mailbox_is_refused_whatever_it_says() {
    let to = "ada@example.test\r\nBcc: eve@example.test";
    for refused in [
        worded().linked("verify", to, TOKEN),
        worded().linked("reset", to, TOKEN),
        worded().plain("taken", to),
    ] {
        assert_eq!(refused.unwrap_err().reason(), MailErrorKind::BadMail);
    }
}

#[test]
fn a_notice_of_a_kind_the_wording_does_not_say_is_refused_by_its_kind() {
    let worded = worded();
    assert_eq!(
        worded.linked("taken", ADA, "t"),
        Err(MailError::unworded("taken"))
    );
    assert_eq!(
        worded.linked("sign_in", ADA, "t"),
        Err(MailError::unworded("sign_in"))
    );
    assert_eq!(
        worded.plain("verify", ADA),
        Err(MailError::unworded("verify"))
    );
    assert_eq!(
        worded.plain("reset", ADA),
        Err(MailError::unworded("reset"))
    );
    assert!(worded.linked("verify", ADA, "t").is_ok());
    assert!(worded.linked("reset", ADA, "t").is_ok());
    assert!(worded.plain("taken", ADA).is_ok());
}

#[test]
fn a_wording_that_leaves_a_notice_out_is_not_whole() {
    let verify = || Wording::new().verify(VERIFY_AT, verifying()).unwrap();
    let all_but = [
        (Wording::new(), "verify"),
        (
            Wording::new()
                .reset(RESET_AT, resetting())
                .unwrap()
                .taken(telling_taken())
                .unwrap(),
            "verify",
        ),
        (verify(), "reset"),
        (verify().taken(telling_taken()).unwrap(), "reset"),
        (verify().reset(RESET_AT, resetting()).unwrap(), "taken"),
    ];
    for (wording, missing) in all_but {
        let refused = wording.whole().unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::Unworded, "{missing}");
        assert_eq!(refused.notice(), Some(missing));
        assert_eq!(
            refused.to_string(),
            format!("a notice has no wording ({missing})")
        );
    }
}

#[test]
fn a_callback_is_an_address_of_https_or_of_http_at_this_machine() {
    for callback in [
        "",
        "/verify",
        "notes.example/verify",
        "http://notes.example/verify",
        "ftp://notes.example/verify",
        "https://notes.example/verify#top",
        "https://ada:pw@notes.example/verify",
        "https://notes.example/verify\r\nBcc: eve@example.test",
        "https://notes.example/a b",
    ] {
        let refused = Wording::new().verify(callback, verifying()).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::BadCallback, "{callback:?}");
        let refused = Wording::new().reset(callback, resetting()).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::BadCallback, "{callback:?}");
    }
    for callback in [VERIFY_AT, RESET_AT, "http://localhost:3000/verify"] {
        assert!(Wording::new().verify(callback, verifying()).is_ok());
        assert!(Wording::new().reset(callback, resetting()).is_ok());
    }
}

#[test]
fn a_link_needs_a_place_in_each_part_and_a_mail_with_no_link_has_none() {
    let no_place = Template::new("Verify", "Follow the link.");
    let half = Template::new("Verify", "{link}").html("<p>Follow it.</p>");
    for template in [no_place, half] {
        let refused = Wording::new().verify(VERIFY_AT, template.clone());
        assert_eq!(refused.unwrap_err().reason(), MailErrorKind::Unmarked);
        let refused = Wording::new().reset(RESET_AT, template);
        assert_eq!(refused.unwrap_err().reason(), MailErrorKind::Unmarked);
    }
    for template in [verifying(), Template::new("s", "t").html("{link}")] {
        let refused = Wording::new().taken(template).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::Marked);
    }
    // The callback is judged first: a wording is not read for an
    // address no link is written at.
    let refused = Wording::new().verify("/verify", Template::new("s", "t"));
    assert_eq!(refused.unwrap_err().reason(), MailErrorKind::BadCallback);
}

#[test]
fn a_wording_is_changed_a_notice_at_a_time() {
    let other = Template::new("Confirm", "Confirm: {link}");
    let changed = wording()
        .verify("https://notes.example/confirm", other)
        .unwrap();
    assert_ne!(changed, wording());
    let worded = changed.whole().unwrap();
    let mail = worded.linked("verify", ADA, TOKEN).unwrap();
    assert_eq!(mail.subject, "Confirm");
    assert!(
        mail.text
            .starts_with("Confirm: https://notes.example/confirm?token=")
    );
    // The others stand as they were.
    assert_eq!(
        worded.linked("reset", ADA, TOKEN).unwrap().subject,
        "Set a new password"
    );
    assert_eq!(
        worded.plain("taken", ADA).unwrap().subject,
        "Somebody asked"
    );
    assert_eq!(Wording::new(), Wording::default());
}

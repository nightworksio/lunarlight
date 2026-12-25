use std::future::{Future, ready};
use std::sync::Mutex;
use std::time::Duration;

use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_moth_auth::{Addresses, LinkMail, LinkPorts, MagicLinks, Recorded, Unkept};
use lunarlight_testkit::{FakeClock, FakeKv, FakeRandom};
use lunarlight_token::{Keys, Signing, Token};

use super::*;
use crate::testing::{ADA, Kept, mailer, run};

const VERIFY_AT: &str = "https://notes.example/verify";
const RESET_AT: &str = "https://notes.example/account?do=reset";
const SIGN_IN_AT: &str = "https://notes.example/in";

/// The token the tests' notices carry.
fn token() -> Token {
    Token::random(&FakeRandom::seeded(4)).unwrap()
}

fn verify() -> Notice {
    Notice::Verify {
        address: ADA.to_owned(),
        token: token(),
        lasts: Duration::from_mins(60),
    }
}

fn reset() -> Notice {
    Notice::Reset {
        address: ADA.to_owned(),
        token: token(),
        lasts: Duration::from_mins(15),
    }
}

fn taken() -> Notice {
    Notice::Taken {
        address: ADA.to_owned(),
    }
}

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

/// What sends every notice, into a transport that keeps each.
fn notifier() -> Notifier<Kept, FakeClock, FakeRandom> {
    mailer(Kept::taking()).notifying(wording()).unwrap()
}

/// Everybody signs in by any address, as one account.
struct Anybody;

impl Addresses for Anybody {
    fn subject(&self, _: &str) -> impl Future<Output = Result<Option<String>, Unkept>> + Send {
        ready(Ok(Some("reader-3".to_owned())))
    }
}

/// The links of an application that words its mail with or without an
/// HTML part.
fn links(html: bool) -> MagicLinks {
    let key = || SharedKey::new(Secret::named("LINK_KEY", vec![5; 32])).unwrap();
    let signing = Signing::hmac("links-a", key()).unwrap();
    let keys = Keys::new().hmac("links-a", key()).unwrap();
    let mail = LinkMail::new("Your link to Notes", "Open {link} to sign in.").unwrap();
    let mail = if html {
        mail.html("<p><a href=\"{link}\">Open Notes</a></p>")
            .unwrap()
    } else {
        mail
    };
    MagicLinks::new(signing, keys, SIGN_IN_AT, mail).unwrap()
}

/// What asking `links` for a link by [`ADA`] answers, the link sent
/// through `sender`.
fn asked<M: Sender>(links: &MagicLinks, sender: &M) -> bool {
    let (who, kv, crypto) = (
        Anybody,
        FakeKv::default(),
        RustCrypto::new(FakeRandom::seeded(2)),
    );
    let (random, clock) = (FakeRandom::seeded(3), crate::testing::clock());
    let ports = LinkPorts {
        addresses: &who,
        kv: &kv,
        crypto: &crypto,
        random: &random,
        clock: &clock,
    };
    run(links.ask(&ports, sender, ADA, None)).is_ok()
}

/// The notice of a sign-in link, as `lunarlight-moth-auth` hands it over.
fn sign_in(html: bool) -> Notice {
    let recorded = Recorded::new();
    assert!(asked(&links(html), &recorded));
    recorded.last().unwrap()
}

/// What a notifier told of the notices it could not send.
#[derive(Default)]
struct Heard(Mutex<Vec<(&'static str, MailError)>>);

impl Heard {
    fn all(&self) -> Vec<(&'static str, MailError)> {
        self.0.lock().unwrap().clone()
    }
}

/// A notifier over `transport` that tells `heard`.
fn hearing(transport: Kept, heard: &Arc<Heard>) -> Notifier<Kept, FakeClock, FakeRandom> {
    let heard = Arc::clone(heard);
    let notifier = mailer(transport).notifying(wording()).unwrap();
    notifier.telling(move |kind, error| heard.0.lock().unwrap().push((kind, error.clone())))
}

#[test]
fn the_link_that_verifies_is_the_callback_with_the_token_as_its_parameter() {
    assert_eq!(TOKEN_PARAMETER, "token");
    let token = token();
    let token = token.expose();
    let mail = notifier().mail(&verify()).unwrap();
    assert_eq!(mail.subject, "Verify your address");
    assert_eq!(mail.text, format!("Verify: {VERIFY_AT}?token={token}"));
    assert_eq!(
        mail.html,
        Some(format!("<a href=\"{VERIFY_AT}?token={token}\">Verify</a>"))
    );
    assert_eq!(mail.to.len(), 1);
    assert_eq!(mail.to[0].written(), ADA);
}

#[test]
fn a_callback_with_a_query_takes_the_token_after_it_escaped_in_the_html() {
    let token = token();
    let token = token.expose();
    let mail = notifier().mail(&reset()).unwrap();
    assert_eq!(mail.subject, "Set a new password");
    assert_eq!(mail.text, format!("Reset: {RESET_AT}&token={token}"));
    assert_eq!(
        mail.html,
        Some(format!(
            "<a href=\"{RESET_AT}&amp;token={token}\">Reset</a>"
        ))
    );
}

#[test]
fn an_address_that_is_taken_is_told_so_and_sent_no_link() {
    let mail = notifier().mail(&taken()).unwrap();
    assert_eq!(mail.subject, "Somebody asked");
    assert_eq!(mail.text, "An account was asked for by your address.");
    assert_eq!(mail.html, None);
    assert_eq!(mail.to[0].written(), ADA);
}

#[test]
fn a_sign_in_link_is_sent_as_it_was_written_with_or_without_wording() {
    for html in [true, false] {
        let notice = sign_in(html);
        let letter = notice.letter().unwrap();
        let link = letter.link().expose().clone();
        assert!(
            link.starts_with("https://notes.example/in?token="),
            "{link}"
        );
        for notifier in [notifier(), mailer(Kept::taking()).lettering()] {
            let mail = notifier.mail(&notice).unwrap();
            assert_eq!(mail.subject, "Your link to Notes");
            assert_eq!(mail.text, format!("Open {link} to sign in."));
            let part = format!("<p><a href=\"{link}\">Open Notes</a></p>");
            assert_eq!(mail.html, html.then_some(part));
            assert_eq!(mail.to[0].written(), ADA);
        }
    }
}

#[test]
fn a_notifier_of_sign_in_links_alone_refuses_every_other_notice_by_its_kind() {
    let notifier = mailer(Kept::taking()).lettering();
    for (notice, kind) in [(verify(), "verify"), (reset(), "reset"), (taken(), "taken")] {
        let refused = notifier.mail(&notice).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::Unworded, "{kind}");
        assert_eq!(refused.notice(), Some(kind));
    }
    assert_eq!(
        run(notifier.notify(verify())),
        Err(MailError::unworded("verify"))
    );
    assert_eq!(
        notifier.mailer().transport().written(),
        Vec::<String>::new()
    );
}

#[test]
fn a_notice_of_a_kind_the_wording_does_not_say_is_refused_by_its_kind() {
    let worded = notifier().worded.unwrap();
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
fn a_wording_that_leaves_a_notice_out_is_refused_as_the_notifier_is_made() {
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
        let refused = mailer(Kept::taking()).notifying(wording).unwrap_err();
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
    let notifier = mailer(Kept::taking()).notifying(changed).unwrap();
    let mail = notifier.mail(&verify()).unwrap();
    assert_eq!(mail.subject, "Confirm");
    assert!(
        mail.text
            .starts_with("Confirm: https://notes.example/confirm?token=")
    );
    // The others stand as they were.
    assert_eq!(
        notifier.mail(&reset()).unwrap().subject,
        "Set a new password"
    );
    assert_eq!(notifier.mail(&taken()).unwrap().subject, "Somebody asked");
    assert_eq!(Wording::new(), Wording::default());
}

#[test]
fn a_notice_is_written_and_handed_to_the_transport() {
    let notifier = notifier();
    assert_eq!(run(notifier.notify(taken())), Ok(Carried::new("kept")));
    let written = notifier.mailer().transport().written();
    assert_eq!(written.len(), 1);
    assert!(
        written[0].contains("\r\nTo: <ada@example.test>\r\n"),
        "{}",
        written[0]
    );
    assert!(
        written[0].contains("\r\nSubject: Somebody asked\r\n"),
        "{}",
        written[0]
    );
    assert!(written[0].ends_with("\r\n\r\nAn account was asked for by your address.\r\n"));
}

#[test]
fn the_port_sends_a_notice_and_answers_nothing_else() {
    let heard = Arc::new(Heard::default());
    let notifier = hearing(Kept::taking(), &heard);
    assert_eq!(run(Sender::send(&notifier, verify())), Ok(()));
    let written = notifier.mailer().transport().written();
    assert!(
        written[0].contains("\r\nSubject: Verify your address\r\n"),
        "{}",
        written[0]
    );
    assert_eq!(heard.all(), [] as [(&str, MailError); 0]);
}

#[test]
fn a_sign_in_link_asked_for_goes_out_through_the_port() {
    let notifier = mailer(Kept::taking()).lettering();
    assert!(asked(&links(true), &notifier));
    let written = notifier.mailer().transport().written();
    assert_eq!(written.len(), 1);
    assert!(
        written[0].contains("\r\nSubject: Your link to Notes\r\n"),
        "{}",
        written[0]
    );
    assert!(
        written[0].contains("multipart/alternative"),
        "{}",
        written[0]
    );
}

#[test]
fn a_notice_that_was_not_sent_is_unsent_and_why_is_told_by_its_kind() {
    let heard = Arc::new(Heard::default());
    let failing = Kept::answering(Err(MailError::undelivered(true)));
    let notifier = hearing(failing, &heard);
    assert_eq!(run(Sender::send(&notifier, reset())), Err(Unsent));
    assert_eq!(heard.all(), [("reset", MailError::undelivered(true))]);
    // The answer is the same with nothing to tell.
    let silent = mailer(Kept::answering(Err(MailError::undelivered(false))));
    let silent = silent.notifying(wording()).unwrap();
    assert_eq!(run(Sender::send(&silent, taken())), Err(Unsent));
}

#[test]
fn an_address_no_mail_is_sent_to_is_unsent_and_named_by_nothing() {
    let heard = Arc::new(Heard::default());
    let notifier = hearing(Kept::taking(), &heard);
    let notice = Notice::Taken {
        address: "ada@example.test\r\nBcc: eve@example.test".to_owned(),
    };
    assert_eq!(run(Sender::send(&notifier, notice)), Err(Unsent));
    let told = heard.all();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].0, "taken");
    assert_eq!(told[0].1.reason(), MailErrorKind::BadMail);
    let shown = format!("{:?} {}", told[0].1, told[0].1);
    assert!(!shown.contains("example.test"), "{shown}");
    assert_eq!(
        notifier.mailer().transport().written(),
        Vec::<String>::new()
    );
}

#[test]
fn a_notifier_and_a_wording_show_no_link_that_was_sent() {
    let heard = Arc::new(Heard::default());
    let shown = format!("{:?}", hearing(Kept::taking(), &heard));
    assert!(shown.starts_with("Notifier { mailer: Mailer { "), "{shown}");
    assert!(shown.ends_with(", worded: true, told: true }"), "{shown}");
    let bare = format!("{:?}", mailer(Kept::taking()).lettering());
    assert!(bare.ends_with(", worded: false, told: false }"), "{bare}");
}

use std::future::{Future, ready};
use std::sync::Mutex;
use std::time::Duration;

use lunarlight_crypto::SharedKey;
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_mailer::{Mailbox, Template};
use lunarlight_secret::Secret;
use lunarlight_signin::{
    AccountsError, Addresses, Contact, LinkMail, LinkPorts, MagicLinks, Outbox,
};
use lunarlight_testkit::{
    FakeKv, FakeNotices, FakeRandom, FakeTransport, StoppedClock, answered, sendable,
};
use lunarlight_token::{Keys, Signing, Token};

use super::*;

/// The address the tests' notices are sent to.
const ADA: &str = "ada@example.test";

/// What `future` answers, which every port here answers at once; it must
/// be one a host may move to another thread.
fn run<F: Future + Send>(future: F) -> F::Output {
    answered(sendable(future)).unwrap()
}

/// The mailer of the tests' application, over `transport`.
fn mailer(transport: FakeTransport) -> Mailer<FakeTransport, StoppedClock, FakeRandom> {
    let from = Mailbox::parse("hello@notes.example").unwrap();
    let (clock, random) = (StoppedClock::default(), FakeRandom::seeded(1));
    Mailer::new(from, "notes.example", transport, clock, random).unwrap()
}

/// The token the tests' notices carry.
fn token() -> Token {
    Token::random(&FakeRandom::seeded(4)).unwrap()
}

fn verify() -> Notice {
    Notice::Verify {
        to: ADA.into(),
        token: token(),
        lasts: Duration::from_mins(60),
    }
}

fn reset() -> Notice {
    Notice::Reset {
        to: ADA.into(),
        token: token(),
        lasts: Duration::from_mins(15),
    }
}

fn taken() -> Notice {
    Notice::Taken { to: ADA.into() }
}

/// A wording of every notice, each told from the others by its subject.
fn wording() -> Wording {
    Wording::new()
        .verify("https://notes.example/v", Template::new("V", "{link}"))
        .and_then(|some| some.reset("https://notes.example/r", Template::new("R", "{link}")))
        .and_then(|some| some.taken(Template::new("T", "It is yours.")))
        .and_then(|some| some.password_changed(Template::new("New", "It is new.")))
        .and_then(|some| some.passkey(Template::new("Pass", "One was added.")))
        .and_then(|some| some.factor_on(Template::new("On", "It is on.")))
        .and_then(|some| some.factor_off(Template::new("Off", "It is off.")))
        .and_then(|some| some.app_off(Template::new("Wrong", "Too many were.")))
        .and_then(|some| some.recovery_codes(Template::new("Codes", "They are new.")))
        .and_then(|some| some.recovery_used(Template::new("Used", "One was used.")))
        .and_then(|some| some.access_key(Template::new("Key", "{name} was made.")))
        .unwrap()
}

/// What sends every notice, into a transport that keeps each.
fn notifier() -> Notifier<FakeTransport, StoppedClock, FakeRandom> {
    Notifier::new(mailer(FakeTransport::default()), wording()).unwrap()
}

/// What sends sign-in links alone, into a transport that keeps each.
fn lettering() -> Notifier<FakeTransport, StoppedClock, FakeRandom> {
    Notifier::lettering(mailer(FakeTransport::default()))
}

/// Each mail `notifier`'s transport was handed, as it was written.
fn written(notifier: &Notifier<FakeTransport, StoppedClock, FakeRandom>) -> Vec<String> {
    let sent = notifier.mailer().transport().sent();
    let texts = sent.iter().map(|outgoing| outgoing.written().text());
    texts.map(str::to_owned).collect()
}

/// Everybody signs in by any address, as one account.
struct Anybody;

impl Addresses for Anybody {
    fn subject(
        &self,
        _: &str,
    ) -> impl Future<Output = Result<Option<String>, AccountsError>> + Send {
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
    MagicLinks::new(signing, keys, "https://notes.example/in", mail).unwrap()
}

/// Whether a link of `links` was asked for by [`ADA`] and sent, through
/// `sender`.
fn asked<M: Notices + Send + 'static>(links: &MagicLinks, sender: &Arc<M>) -> bool {
    let (who, kv, crypto) = (
        Anybody,
        FakeKv::default(),
        RustCrypto::new(FakeRandom::seeded(2)),
    );
    let random = FakeRandom::seeded(3);
    let clock = StoppedClock::at("2026-12-14T09:00:00Z".parse().unwrap());
    let ports = LinkPorts {
        addresses: &who,
        kv: &kv,
        crypto: &crypto,
        random: &random,
        clock: &clock,
    };
    let outbox = Outbox::new(Arc::clone(sender), |_| {});
    let answer = run(links.ask(&ports, &outbox, ADA, None));
    run(outbox.finish().unwrap());
    answer.is_ok()
}

/// The notice of a sign-in link, as `lunarlight-signin` hands it over.
fn sign_in(html: bool) -> Notice {
    let notices = Arc::new(FakeNotices::default());
    assert!(asked(&links(html), &notices));
    notices.take_last().unwrap()
}

/// What a notifier told of the notices it could not send.
#[derive(Default)]
struct Heard(Mutex<Vec<(&'static str, MailError)>>);

impl Heard {
    fn all(&self) -> Vec<(&'static str, MailError)> {
        self.0.lock().unwrap().clone()
    }
}

/// A notifier of every notice that tells `heard`.
fn hearing(heard: &Arc<Heard>) -> Notifier<FakeTransport, StoppedClock, FakeRandom> {
    let heard = Arc::clone(heard);
    notifier().telling(move |kind, error| heard.0.lock().unwrap().push((kind, error.clone())))
}

#[test]
fn each_notice_is_worded_as_its_kind_is_with_its_token_in_its_link() {
    let (notifier, token) = (notifier(), token());
    let token = token.expose();
    let linked = |subject: &str, callback: &str| {
        Mail::new(ADA, subject, &format!("{callback}?token={token}")).unwrap()
    };
    assert_eq!(
        notifier.mail(&verify()),
        Ok(linked("V", "https://notes.example/v"))
    );
    assert_eq!(
        notifier.mail(&reset()),
        Ok(linked("R", "https://notes.example/r"))
    );
    assert_eq!(
        notifier.mail(&taken()),
        Ok(Mail::new(ADA, "T", "It is yours.").unwrap())
    );
}

#[test]
fn a_change_to_an_account_is_worded_as_its_kind_is_and_a_key_by_its_name() {
    let notifier = notifier();
    let to = || ADA.into();
    let name = "a script".to_owned();
    let mails = [
        (Notice::PasswordChanged { to: to() }, "New", "It is new."),
        (Notice::Passkey { to: to() }, "Pass", "One was added."),
        (Notice::FactorOn { to: to() }, "On", "It is on."),
        (Notice::FactorOff { to: to() }, "Off", "It is off."),
        (Notice::AppOff { to: to() }, "Wrong", "Too many were."),
        (Notice::RecoveryCodes { to: to() }, "Codes", "They are new."),
        (Notice::RecoveryUsed { to: to() }, "Used", "One was used."),
        (
            Notice::AccessKey { to: to(), name },
            "Key",
            "a script was made.",
        ),
    ];
    for (notice, subject, text) in mails {
        let mail = Mail::new(ADA, subject, text).unwrap();
        assert_eq!(notifier.mail(&notice), Ok(mail));
    }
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
        let text = format!("Open {link} to sign in.");
        let mail = Mail::new(ADA, "Your link to Notes", &text).unwrap();
        let mail = if html {
            mail.html(&format!("<p><a href=\"{link}\">Open Notes</a></p>"))
        } else {
            mail
        };
        for notifier in [notifier(), lettering()] {
            assert_eq!(notifier.mail(&notice), Ok(mail.clone()), "{html}");
        }
    }
}

#[test]
fn a_notifier_of_sign_in_links_alone_refuses_every_other_notice_by_its_kind() {
    let notifier = lettering();
    for (notice, kind) in [(verify(), "verify"), (reset(), "reset"), (taken(), "taken")] {
        assert_eq!(notifier.mail(&notice), Err(MailError::unworded(kind)));
    }
    assert_eq!(
        run(notifier.notify(verify())),
        Err(MailError::unworded("verify"))
    );
    assert_eq!(written(&notifier), Vec::<String>::new());
}

#[test]
fn a_wording_that_leaves_a_notice_out_is_refused_as_the_notifier_is_made() {
    let made = Notifier::new(mailer(FakeTransport::default()), Wording::new());
    assert_eq!(made.unwrap_err(), MailError::unworded("verify"));
}

#[test]
fn a_notice_is_written_and_handed_to_the_transport() {
    let notifier = notifier();
    assert_eq!(
        run(notifier.notify(taken())).map(|carried| carried.by()),
        Ok("fake")
    );
    let written = written(&notifier);
    assert_eq!(written.len(), 1);
    assert!(
        written[0].contains("\r\nTo: <ada@example.test>\r\n"),
        "{}",
        written[0]
    );
    assert!(
        written[0].ends_with("\r\n\r\nIt is yours.\r\n"),
        "{}",
        written[0]
    );
}

#[test]
fn the_port_sends_a_notice_and_answers_nothing_else() {
    let heard = Arc::new(Heard::default());
    let notifier = hearing(&heard);
    assert_eq!(run(Notices::send(&notifier, verify())), Ok(()));
    let written = written(&notifier);
    assert!(written[0].contains("\r\nSubject: V\r\n"), "{}", written[0]);
    assert_eq!(heard.all(), [] as [(&str, MailError); 0]);
}

#[test]
fn a_sign_in_link_asked_for_goes_out_through_the_port() {
    let notifier = Arc::new(lettering());
    assert!(asked(&links(true), &notifier));
    let written = written(&notifier);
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
    let telling = hearing(&heard);
    let away = MailError::undelivered(true);
    telling.mailer().transport().fail_next(away.clone());
    assert_eq!(run(Notices::send(&telling, reset())), Err(NoticesError));
    assert_eq!(heard.all(), [("reset", away.clone())]);
    // The answer is the same with nothing to tell.
    let silent = notifier();
    silent.mailer().transport().fail_next(away);
    assert_eq!(run(Notices::send(&silent, taken())), Err(NoticesError));
}

#[test]
fn an_address_no_mail_is_sent_to_is_unsent_and_named_by_nothing() {
    let heard = Arc::new(Heard::default());
    let notifier = hearing(&heard);
    let notice = Notice::Taken {
        to: "ada@example.test\r\nBcc: eve@example.test".into(),
    };
    assert_eq!(run(Notices::send(&notifier, notice)), Err(NoticesError));
    let told = heard.all();
    assert_eq!(told.len(), 1);
    assert_eq!((told[0].0, told[0].1.kind()), ("taken", "bad_mail"));
    let shown = format!("{:?} {}", told[0].1, told[0].1);
    assert!(!shown.contains("example.test"), "{shown}");
    assert_eq!(written(&notifier), Vec::<String>::new());
}

#[test]
fn a_notifier_shows_whether_it_is_worded_and_tells_and_no_more() {
    let shown = format!("{:?}", hearing(&Arc::default()));
    assert!(shown.starts_with("Notifier { mailer: Mailer { "), "{shown}");
    assert!(
        shown.ends_with(", worded: true, others: 0, told: true }"),
        "{shown}"
    );
    let bare = format!("{:?}", lettering());
    assert!(
        bare.ends_with(", worded: false, others: 0, told: false }"),
        "{bare}"
    );
}

#[test]
fn a_notice_is_worded_in_the_nearest_language_to_its_reader_s() {
    let tag = |text: &str| -> Tag { text.parse().unwrap() };
    let taken_as = |subject: &str| wording().taken(Template::new(subject, "Van jou.")).unwrap();
    let notifier = notifier()
        .also(&tag("nl"), taken_as("Oud"))
        .and_then(|notifier| notifier.also(&tag("NL"), taken_as("Bezet")))
        .unwrap();
    for (language, subject) in [
        (Some("nl"), "Bezet"),
        (Some("nl-BE"), "Bezet"),
        (Some("fr"), "T"),
        (None, "T"),
    ] {
        let to = Contact::new(ADA);
        let to = match language {
            Some(language) => to.reads(tag(language)),
            None => to,
        };
        run(notifier.notify(Notice::Taken { to })).unwrap();
        let mail = written(&notifier).pop().unwrap();
        let line = format!("Subject: {subject}\r\n");
        assert!(mail.contains(&line), "{language:?}: {mail}");
    }
    // Each language words every notice, or the application does not start.
    let refused = notifier.also(&tag("de"), Wording::new()).unwrap_err();
    assert_eq!(refused.kind(), "unworded");
}

#[test]
fn a_notifier_of_letters_words_the_languages_it_is_given() {
    let dutch: Tag = "nl".parse().unwrap();
    let notifier = lettering().also(&dutch, wording()).unwrap();
    assert!(run(notifier.notify(taken())).is_err());
    let to = Contact::new(ADA).reads(dutch);
    assert!(run(notifier.notify(Notice::Taken { to })).is_ok());
}

use lunarlight_mail::Kind;
use lunarlight_testkit::FakeRandom;

use super::*;
use crate::testing::{ADA, DOMAIN, FROM, ID, Kept, WRITTEN, clock, mail, mailer, reason, run};

/// A mailer of the tests' sender at `domain`.
fn at(domain: &str) -> Result<Mailer<Kept, (), ()>, MailError> {
    Mailer::new(
        Mailbox::parse(FROM).unwrap(),
        domain,
        Kept::taking(),
        (),
        (),
    )
}

/// A mailer whose random bytes are those of `seed`, without end.
fn seeded(seed: u64) -> Mailer<Kept, lunarlight_testkit::StoppedClock, FakeRandom> {
    let from = Mailbox::parse(FROM).unwrap();
    Mailer::new(
        from,
        DOMAIN,
        Kept::taking(),
        clock(),
        FakeRandom::seeded(seed),
    )
    .unwrap()
}

#[test]
fn a_mail_is_written_dated_and_known_by_a_drawn_id_and_handed_to_the_transport() {
    let mailer = mailer(Kept::taking());
    assert_eq!(run(mailer.send(mail())), Ok(Carried::new("kept")));
    assert_eq!(mailer.transport().written(), [WRITTEN]);
    assert!(WRITTEN.contains(&format!("\r\nMessage-ID: <{ID}>\r\n")));
}

#[test]
fn a_mail_with_an_html_part_is_written_with_both_as_alternatives() {
    let mailer = mailer(Kept::taking());
    let mail = mail().html("<p>It waits for you.</p>");
    assert_eq!(run(mailer.send(mail)), Ok(Carried::new("kept")));
    let written = mailer.transport.written();
    let text = &written[0];
    assert!(
        text.contains("Content-Type: multipart/alternative; "),
        "{text}"
    );
    assert!(text.contains("\r\n\r\nIt waits for you.\r\n"), "{text}");
    assert!(
        text.contains("\r\n\r\n<p>It waits for you.</p>\r\n"),
        "{text}"
    );
}

#[test]
fn replies_go_where_the_mail_says_and_else_where_the_mailer_does() {
    let help = Mailbox::parse("help@notes.example").unwrap();
    let mailer = seeded(1).reply_to(help);
    run(mailer.send(mail())).unwrap();
    run(mailer.send(mail().reply_to("ada@notes.example").unwrap())).unwrap();
    let written = mailer.transport.written();
    assert!(!WRITTEN.contains("Reply-To"));
    assert!(written[0].contains("\r\nReply-To: <help@notes.example>\r\n"));
    assert!(written[1].contains("\r\nReply-To: <ada@notes.example>\r\n"));
    assert!(!written[1].contains("help@notes.example"));
}

#[test]
fn each_message_is_known_by_an_id_of_its_own_at_the_mailers_domain() {
    let mailer = seeded(7);
    run(mailer.send(mail())).unwrap();
    run(mailer.send(mail())).unwrap();
    let ids: Vec<String> = mailer
        .transport
        .written()
        .iter()
        .map(|text| {
            let (_, from) = text.split_once("\r\nMessage-ID: <").unwrap();
            from.split_once(">\r\n").unwrap().0.to_owned()
        })
        .collect();
    assert_ne!(ids[0], ids[1]);
    for id in ids {
        let (left, domain) = id.split_once('@').unwrap();
        assert_eq!(domain, DOMAIN);
        assert_eq!(left.len(), 32);
        assert!(left.bytes().all(|byte| byte.is_ascii_hexdigit()), "{left}");
    }
}

#[test]
fn a_domain_that_is_no_host_name_is_refused_as_the_mailer_is_built() {
    for domain in [
        "",
        "notes example",
        "notes.example>\r\nBcc: eve@example.test",
        "-",
    ] {
        let error = at(domain).unwrap_err();
        assert_eq!(error.reason(), MailErrorKind::BadDomain, "{domain:?}");
        let engine = error.engine().unwrap();
        assert_eq!(engine.reason(), Kind::BadMessageId, "{domain:?}");
    }
    assert_eq!(
        at(DOMAIN).map(|mailer| mailer.domain),
        Ok(DOMAIN.to_owned())
    );
}

#[test]
fn a_mail_is_held_to_the_mailers_bound_as_it_is_written() {
    let fits = mailer(Kept::taking()).most(WRITTEN.len());
    assert_eq!(fits.most_bytes(), WRITTEN.len());
    assert_eq!(run(fits.send(mail())), Ok(Carried::new("kept")));
    let over = mailer(Kept::taking()).most(WRITTEN.len() - 1);
    let refused = run(over.send(mail())).unwrap_err();
    assert_eq!(refused.reason(), MailErrorKind::BadMail);
    let engine = refused.engine().unwrap();
    assert_eq!(engine.reason(), Kind::TooLarge);
    assert_eq!(engine.sizes(), Some((WRITTEN.len(), WRITTEN.len() - 1)));
    assert_eq!(over.transport.written(), Vec::<String>::new());
    assert_eq!(mailer(Kept::taking()).most_bytes(), MOST_MESSAGE_BYTES);
}

#[test]
fn a_recipient_named_twice_and_more_than_a_message_takes_are_refused() {
    let mailer = seeded(3);
    let twice = mail().also(ADA).unwrap();
    assert_eq!(reason(run(mailer.send(twice))), Kind::RepeatedRecipient);
    let mut many = mail();
    for place in 1..=lunarlight_mail::MOST_RECIPIENTS {
        many = many.also(&format!("reader{place}@example.test")).unwrap();
    }
    assert_eq!(reason(run(mailer.send(many))), Kind::TooManyRecipients);
    assert_eq!(mailer.transport.written(), Vec::<String>::new());
}

#[test]
fn a_mail_goes_to_each_of_its_recipients() {
    let mailer = mailer(Kept::taking());
    let mail = mail().also("Grace <grace@example.test>").unwrap();
    run(mailer.send(mail)).unwrap();
    let written = mailer.transport.written();
    let text = &written[0];
    assert!(text.contains("\r\nTo: <ada@example.test>,"), "{text}");
    assert!(
        text.contains("\"Grace\" <grace@example.test>\r\n"),
        "{text}"
    );
}

#[test]
fn a_host_with_no_random_bytes_sends_nothing() {
    let from = Mailbox::parse(FROM).unwrap();
    let short = FakeRandom::of([0xab; 15]);
    let mailer = Mailer::new(from, DOMAIN, Kept::taking(), clock(), short).unwrap();
    let refused = run(mailer.send(mail())).unwrap_err();
    assert_eq!(refused.reason(), MailErrorKind::Unrandom);
    assert_eq!(refused.engine(), None);
    assert_eq!(mailer.transport.written(), Vec::<String>::new());
}

#[test]
fn what_the_transport_answers_is_the_mailers_answer() {
    let failing = mailer(Kept::answering(Err(MailError::undelivered(true))));
    assert_eq!(run(failing.send(mail())), Err(MailError::undelivered(true)));
    assert_eq!(failing.transport.written(), [WRITTEN]);
    let known = Carried::new("kept").identified("b7bc2f4a");
    let taking = mailer(Kept::answering(Ok(known.clone())));
    assert_eq!(run(taking.send(mail())), Ok(known));
}

#[test]
fn a_mailer_shows_whom_it_sends_as_and_none_of_its_ports() {
    let mailer = at(DOMAIN).unwrap().most(4096);
    let shown = format!("{mailer:?}");
    assert!(shown.starts_with("Mailer { from: Mailbox { "), "{shown}");
    assert!(
        shown.ends_with("reply_to: None, domain: \"notes.example\", most: 4096, .. }"),
        "{shown}"
    );
}

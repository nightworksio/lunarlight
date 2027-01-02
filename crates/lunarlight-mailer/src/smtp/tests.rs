use std::time::Duration;

use lunarlight_http::UnansweredKind;
use lunarlight_mail::{Kind, Stage};
use lunarlight_secret::Secret;
use lunarlight_testkit::{
    FakeRandom, ScriptedDialer, ScriptedStream, StoppedClock, StoppedTimer, sendable,
};

use super::*;
use crate::Mailbox;
use crate::mailer::Mailer;
use crate::testing::{DOMAIN, FROM, WRITTEN, clock, mail};

const HOST: &str = "smtp.notes.example";
const HELLO: &str = "app.notes.example";
const GREETING: &str = "220 smtp.notes.example ESMTP ready\r\n";
const EHLO: &str = "EHLO app.notes.example\r\n";
const MAIL_FROM: &str = "MAIL FROM:<hello@notes.example>\r\n";
const RCPT_TO: &str = "RCPT TO:<ada@example.test>\r\n";

fn server(opening: Opening) -> Smtp {
    Smtp::new(HOST, opening, HELLO).unwrap()
}

/// How the tests sign in: as `sender`, with a password the scripts expect.
fn auth() -> Auth {
    Auth::plain(
        "sender",
        Secret::named("SMTP_PASSWORD", "hunter2-pw".to_owned()),
    )
    .unwrap()
}

/// A server that has greeted and been greeted.
fn greeted() -> ScriptedStream {
    ScriptedStream::default().answers(GREETING).expects(EHLO)
}

/// The script of a server that says goodbye.
fn leaving(stream: ScriptedStream) -> ScriptedStream {
    stream.expects("QUIT\r\n").answers("221 2.0.0 goodbye\r\n")
}

/// The script of a server that takes the tests' mail, from `MAIL FROM`
/// to the end of its message.
fn written(stream: ScriptedStream) -> ScriptedStream {
    stream
        .expects(MAIL_FROM)
        .answers("250 2.1.0 sender ok\r\n")
        .expects(RCPT_TO)
        .answers("250 2.1.5 recipient ok\r\n")
        .expects("DATA\r\n")
        .answers("354 end with a dot\r\n")
        .expects(&format!("{WRITTEN}.\r\n"))
}

/// The script of a server that takes the tests' mail and says goodbye.
fn taking(stream: ScriptedStream) -> ScriptedStream {
    leaving(written(stream).answers("250 2.0.0 queued as 7\r\n"))
}

/// What sending the tests' mail to `server` through `dialer` came to, and
/// how long it took.
fn sent(server: Smtp, dialer: &ScriptedDialer) -> (Result<Carried, MailError>, Duration) {
    let clock = clock();
    let began = clock.now();
    let timer = StoppedTimer::new(&clock);
    let transport = server.over(dialer, clock.clone(), timer.clone());
    let from = Mailbox::parse(FROM).unwrap();
    let random = FakeRandom::of([0xab; 16]);
    let mailer = Mailer::new(from, DOMAIN, transport, clock.clone(), random).unwrap();
    let outcome = timer.ran(sendable(mailer.send(mail()))).unwrap();
    let took = clock.now().duration_since(began);
    (outcome, Duration::try_from(took).unwrap())
}

/// Why sending the tests' mail to `server` through `dialer` failed.
fn unsent(server: Smtp, dialer: &ScriptedDialer) -> MailError {
    let error = sent(server, dialer).0.unwrap_err();
    assert_eq!(error.reason(), MailErrorKind::Undelivered);
    assert_eq!(
        error.providers(),
        [] as [lunarlight_mail::vendors::Error; 0]
    );
    error
}

fn tls(port: u16) -> Dial {
    Dial::tls(HOST, port).unwrap()
}

#[test]
fn a_mail_is_submitted_over_tls_on_465_and_the_session_ends_with_quit() {
    let stream = taking(greeted().answers("250 smtp.notes.example\r\n"));
    let dialer = ScriptedDialer::default().opening(&tls(465), stream);
    let (outcome, took) = sent(server(Opening::Tls), &dialer);
    assert_eq!(outcome, Ok(Carried::new("smtp")));
    assert_eq!(SMTP, "smtp");
    assert_eq!(took, Duration::ZERO);
    assert_eq!(dialer.finish(), Ok(()));
    let transcript = dialer.transcript();
    assert_eq!(transcript[0], "open smtp.notes.example:465 tls");
    assert_eq!(transcript[1], format!("C: {EHLO}"));
    assert_eq!(transcript.last().unwrap(), "CLOSE");
}

#[test]
fn a_server_signs_in_after_starttls_on_587_and_no_log_shows_the_password() {
    let stream = greeted()
        .answers("250-smtp.notes.example\r\n250 STARTTLS\r\n")
        .expects("STARTTLS\r\n")
        .answers("220 2.0.0 begin TLS\r\n")
        .upgrades()
        .expects(EHLO)
        .answers("250-smtp.notes.example\r\n250 AUTH PLAIN\r\n")
        .expects("AUTH PLAIN AHNlbmRlcgBodW50ZXIyLXB3\r\n")
        .answers("235 2.7.0 signed in\r\n");
    let dial = Dial::plain(HOST, 587).unwrap();
    let dialer = ScriptedDialer::default().opening(&dial, taking(stream));
    let server = server(Opening::StartTls).signing_in(auth());
    let shown = format!("{server:?}");
    assert!(shown.contains("port: 587"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
    let (outcome, _) = sent(server, &dialer);
    assert_eq!(outcome, Ok(Carried::new("smtp")));
    assert_eq!(dialer.finish(), Ok(()));
    let transcript = dialer.transcript();
    assert_eq!(transcript[0], "open smtp.notes.example:587 plain");
    assert!(transcript.contains(&"TLS".to_owned()), "{transcript:?}");
    assert!(
        transcript.contains(&"C: AUTH PLAIN [REDACTED:SMTP_PASSWORD]\r\n".to_owned()),
        "{transcript:?}"
    );
    let lines = transcript.join("");
    assert!(!lines.contains("AHNlbmRlcgBodW50ZXIyLXB3"), "{lines}");
}

#[test]
fn a_server_is_reached_on_the_port_its_opening_names_unless_another_is_given() {
    assert_eq!(server(Opening::Tls).port, 465);
    assert_eq!(server(Opening::StartTls).port, 587);
    assert_eq!(server(Opening::Plain).port, 25);
    let stream = taking(greeted().answers("250 smtp.notes.example\r\n"));
    let dialer = ScriptedDialer::default().opening(&tls(2465), stream);
    let server = server(Opening::Tls).port(2465).unwrap();
    assert_eq!(sent(server, &dialer).0, Ok(Carried::new("smtp")));
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(dialer.transcript()[0], "open smtp.notes.example:2465 tls");
}

#[test]
fn a_server_no_mail_could_be_sent_to_is_refused_as_it_is_named() {
    for host in ["", "smtp notes", "smtp.notes.example\r\n"] {
        let refused = Smtp::new(host, Opening::Tls, HELLO).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::BadServer, "{host:?}");
        assert_eq!(refused.engine(), None, "{host:?}");
    }
    for hello in [
        "",
        "app notes",
        "app.notes.example\r\nMAIL FROM:<eve@example.test>",
    ] {
        let refused = Smtp::new(HOST, Opening::Tls, hello).unwrap_err();
        assert_eq!(refused.reason(), MailErrorKind::BadServer, "{hello:?}");
        let engine = refused.engine().unwrap();
        assert_eq!(engine.reason(), Kind::BadHello, "{hello:?}");
    }
    let refused = server(Opening::Tls).port(0).unwrap_err();
    assert_eq!(refused.reason(), MailErrorKind::BadServer);
    assert_eq!(
        server(Opening::Tls).port(1).map(|server| server.port),
        Ok(1)
    );
    // An address stands where a name does, as a relay on the local
    // network is reached.
    let relay = Smtp::new("192.0.2.25", Opening::Plain, "[192.0.2.7]").unwrap();
    assert_eq!(relay.host, "192.0.2.25");
    assert_eq!(relay.auth, None);
    assert_eq!(relay.waits, Waits::new());
}

#[test]
fn a_transient_refusal_may_pass_later_and_a_lasting_one_never_does() {
    let stream = greeted()
        .answers("250 smtp.notes.example\r\n")
        .expects(MAIL_FROM)
        .answers("451 4.7.1 try again later\r\n");
    let dialer = ScriptedDialer::default().opening(&tls(465), leaving(stream));
    let error = unsent(server(Opening::Tls), &dialer);
    assert_eq!(dialer.finish(), Ok(()));
    let engine = error.engine().unwrap();
    assert_eq!(engine.reason(), Kind::Transient);
    assert_eq!(engine.stage(), Some(Stage::Mail));
    assert_eq!(engine.code(), Some(451));
    assert!(error.transient());
    assert!(!error.perhaps_sent());
    assert_eq!(error.retry_after(), None);
    assert_eq!(error.failure().kind(), "again");
    let said = error.to_string();
    assert!(
        said.starts_with("the mail was not sent: the SMTP server asked"),
        "{said}"
    );
    assert!(!said.contains("try again later"), "{said}");

    let stream = written(greeted().answers("250 smtp.notes.example\r\n"))
        .answers("554 5.7.1 refused as spam\r\n");
    let dialer = ScriptedDialer::default().opening(&tls(465), leaving(stream));
    let error = unsent(server(Opening::Tls), &dialer);
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(error.engine().unwrap().reason(), Kind::Refused);
    assert!(!error.transient());
    assert!(!error.perhaps_sent());
    assert_eq!(error.failure().kind(), "never");
}

#[test]
fn a_server_that_cannot_be_reached_may_be_later_and_one_that_may_not_be_never_is() {
    let dialer = ScriptedDialer::default().unreached(&tls(465));
    let error = unsent(server(Opening::Tls), &dialer);
    assert_eq!(dialer.finish(), Ok(()));
    let engine = error.engine().unwrap();
    assert_eq!(engine.reason(), Kind::Unanswered);
    assert_eq!(engine.unanswered(), Some(UnansweredKind::Unconnected));
    assert!(error.transient());
    assert!(!error.perhaps_sent());
    assert_eq!(error.failure().kind(), "again");

    let dialer = ScriptedDialer::default().failing(&tls(465), UnansweredKind::Refused);
    let error = unsent(server(Opening::Tls), &dialer);
    assert_eq!(dialer.finish(), Ok(()));
    let engine = error.engine().unwrap();
    assert_eq!(engine.unanswered(), Some(UnansweredKind::Refused));
    assert!(!error.transient());
    assert_eq!(error.failure().kind(), "never");
}

#[test]
fn a_server_silent_after_the_whole_message_may_have_taken_it() {
    let stream = written(greeted().answers("250 smtp.notes.example\r\n")).silent();
    let dialer = ScriptedDialer::default().opening(&tls(465), stream);
    let (outcome, took) = sent(server(Opening::Tls), &dialer);
    let error = outcome.unwrap_err();
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(took, Duration::from_mins(10));
    assert_eq!(error.reason(), MailErrorKind::Undelivered);
    let engine = error.engine().unwrap();
    assert_eq!(engine.unanswered(), Some(UnansweredKind::TimedOut));
    assert!(error.perhaps_sent());
    assert!(error.transient());
}

#[test]
fn a_server_is_waited_for_as_long_as_its_waits_say() {
    let short = Waits::new().at_most(Duration::from_secs(5));
    let dialer = ScriptedDialer::default().opening(&tls(465), ScriptedStream::default().silent());
    let (outcome, took) = sent(server(Opening::Tls).waits(short), &dialer);
    let error = outcome.unwrap_err();
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(took, Duration::from_secs(5));
    let engine = error.engine().unwrap();
    assert_eq!(engine.stage(), Some(Stage::Greeting));
    assert!(!error.perhaps_sent());
    assert_eq!(server(Opening::Tls).waits(short).waits, short);
}

#[test]
fn no_credential_is_written_over_a_plain_session() {
    let stream = greeted().answers("250-smtp.notes.example\r\n250 AUTH PLAIN\r\n");
    let dial = Dial::plain(HOST, 25).unwrap();
    let dialer = ScriptedDialer::default().opening(&dial, leaving(stream));
    let error = unsent(server(Opening::Plain).signing_in(auth()), &dialer);
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(error.engine().unwrap().reason(), Kind::Cleartext);
    assert!(!error.transient());
    let lines = dialer.transcript().join("");
    assert!(!lines.contains("AUTH"), "{lines}");
}

#[test]
fn the_transport_shows_its_server_and_none_of_its_ports() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let dialer = ScriptedDialer::default();
    let transport = server(Opening::Tls)
        .signing_in(auth())
        .over(&dialer, clock, timer);
    let shown = format!("{transport:?}");
    assert!(
        shown.starts_with("OverSmtp { server: Smtp { host: \"smtp.notes.example\""),
        "{shown}"
    );
    assert!(shown.ends_with(", .. }"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(dialer.dialed(), []);
    assert_eq!(dialer.finish(), Ok(()));
}

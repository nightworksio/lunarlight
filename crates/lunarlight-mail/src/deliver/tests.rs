use std::future::pending;

use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedDialer, ScriptedStream, StoppedClock, StoppedTimer, sendable};

use super::*;
use crate::address::Address;
use crate::auth::Auth;
use crate::dialogue::stuffed;
use crate::error::Kind;
use crate::message::Envelope;

const HOST: &str = "smtp.example.org";
const SECOND: Duration = Duration::from_secs(1);
const MINUTE: Duration = Duration::from_mins(1);
const GREETING: &str = "220 smtp.example.org ESMTP\r\n";
const EHLO: &str = "EHLO client.example.org\r\n";
const OFFER: &str = "250-smtp.example.org\r\n250 AUTH PLAIN\r\n";
const MESSAGE: &str = "Subject: hi\r\n\r\nbody\r\n";
const DATA: &str = "Subject: hi\r\n\r\nbody\r\n.\r\n";

fn envelope() -> Envelope {
    let from = Address::parse("releases@example.org").unwrap();
    let to = vec![Address::parse("ops@example.org").unwrap()];
    Envelope::new(from, to).unwrap()
}

fn sending(opening: Opening) -> Dialogue {
    Dialogue::sending("client.example.org", opening, envelope(), MESSAGE).unwrap()
}

fn signing_in(opening: Opening) -> Dialogue {
    let auth = Auth::plain("sender", Secret::named("PASSWORD", "secret".to_owned())).unwrap();
    sending(opening).signing_in(auth)
}

/// The script of a server that takes the message, from `MAIL FROM` on.
fn takes(stream: ScriptedStream) -> ScriptedStream {
    stream
        .expects("MAIL FROM:<releases@example.org>\r\n")
        .answers("250 2.1.0 ok\r\n")
        .expects("RCPT TO:<ops@example.org>\r\n")
        .answers("250 2.1.5 ok\r\n")
        .expects("DATA\r\n")
        .answers("354 go ahead\r\n")
        .expects(DATA)
        .answers("250 2.0.0 queued\r\n")
}

/// The script of a server that says goodbye.
fn bye(stream: ScriptedStream) -> ScriptedStream {
    stream.expects("QUIT\r\n").answers("221 bye\r\n")
}

/// What delivering `dialogue` to `port` through `dialer` came to, and how
/// long it took.
fn delivered(
    dialer: &(impl Dialer + ?Sized),
    port: u16,
    dialogue: Dialogue,
    waits: Waits,
) -> (Result<Reply, Error>, Duration) {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let work = deliver(dialer, HOST, port, dialogue, waits, &clock, &timer);
    let outcome = timer.ran(work).unwrap();
    let took = clock.now().duration_since(Timestamp::UNIX_EPOCH);
    (outcome, Duration::try_from(took).unwrap())
}

fn tls() -> Dial {
    Dial::tls(HOST, 465).unwrap()
}

fn plain(port: u16) -> Dial {
    Dial::plain(HOST, port).unwrap()
}

#[test]
fn a_message_is_delivered_over_tls_and_the_session_ends_with_quit() {
    let stream = bye(takes(
        ScriptedStream::default()
            .answers(GREETING)
            .expects(EHLO)
            .answers("250 smtp.example.org\r\n"),
    ));
    let dialer = ScriptedDialer::default().opening(&tls(), stream);
    let (outcome, took) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
    assert_eq!(outcome.unwrap().code(), 250);
    assert_eq!(took, Duration::ZERO);
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(
        dialer.transcript(),
        [
            "open smtp.example.org:465 tls",
            "C: EHLO client.example.org\r\n",
            "C: MAIL FROM:<releases@example.org>\r\n",
            "C: RCPT TO:<ops@example.org>\r\n",
            "C: DATA\r\n",
            "C: Subject: hi\r\n\r\nbody\r\n.\r\n",
            "C: QUIT\r\n",
            "CLOSE",
        ]
    );
    let made = dialer.dialed();
    assert!(made[0].opens_secured());
    assert!(!made[0].allows_cleartext());
}

#[test]
fn starttls_secures_the_connection_before_the_credential_and_greets_again() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250-smtp.example.org\r\n250 STARTTLS\r\n")
        .expects("STARTTLS\r\n")
        .answers("220 go ahead\r\n")
        .upgrades()
        .expects(EHLO)
        .answers(OFFER)
        .expects("AUTH PLAIN AHNlbmRlcgBzZWNyZXQ=\r\n")
        .answers("235 ok\r\n");
    let dialer = ScriptedDialer::default().opening(&plain(587), bye(takes(stream)));
    let (outcome, _) = delivered(&dialer, 587, signing_in(Opening::StartTls), Waits::new());
    assert_eq!(outcome.unwrap().code(), 250);
    assert_eq!(dialer.finish(), Ok(()));
    let transcript = dialer.transcript();
    assert_eq!(transcript[0], "open smtp.example.org:587 plain");
    assert_eq!(transcript[3], "TLS");
    assert_eq!(transcript[5], "C: AUTH PLAIN [REDACTED:PASSWORD]\r\n");
    assert!(
        transcript
            .iter()
            .all(|line| !line.contains("AHNlbmRlcgBzZWNyZXQ"))
    );
}

#[test]
fn a_reply_cut_across_reads_is_read_whole() {
    let stream = ScriptedStream::default()
        .answers("220 smtp.exa")
        .answers("mple.org ESMTP\r\n")
        .expects(EHLO)
        .answers("250-smtp.example.org\r\n")
        .answers("250 SIZE 0\r\n");
    let dialer = ScriptedDialer::default().opening(&tls(), bye(takes(stream)));
    let (outcome, _) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
    assert_eq!(outcome.unwrap().code(), 250);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_greeting_that_never_comes_is_given_up_on_after_its_wait() {
    let dialer = ScriptedDialer::default().opening(&tls(), ScriptedStream::default().silent());
    let (outcome, took) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
    let error = outcome.unwrap_err();
    assert_eq!(error.reason(), Kind::Unanswered);
    assert_eq!(error.unanswered(), Some(UnansweredKind::TimedOut));
    assert_eq!(error.stage(), Some(Stage::Greeting));
    assert!(!error.perhaps_delivered());
    assert_eq!(took, Duration::from_mins(5));
    assert_eq!(
        error.connection().unwrap().to_string(),
        "smtp.example.org:465 did not answer in time: nothing came within 300s"
    );
    assert_eq!(
        dialer.transcript(),
        ["open smtp.example.org:465 tls", "CLOSE"]
    );
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn the_greeting_waits_from_the_dial_so_a_dial_that_never_ends_ends_too() {
    let dialer = ScriptedDialer::default().silent(&tls());
    let waits = Waits::new().greeting(SECOND * 30);
    let (outcome, took) = delivered(&dialer, 465, sending(Opening::Tls), waits);
    let error = outcome.unwrap_err();
    assert_eq!(error.unanswered(), Some(UnansweredKind::TimedOut));
    assert_eq!(error.stage(), Some(Stage::Greeting));
    assert_eq!(took, SECOND * 30);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_greeting_that_comes_late_but_in_time_is_taken() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let stream = ScriptedStream::default()
        .answers_at(GREETING, Duration::from_mins(4), &timer)
        .expects(EHLO)
        .answers("250 smtp.example.org\r\n");
    let dialer = ScriptedDialer::default().opening(&tls(), bye(takes(stream)));
    let work = deliver(
        &dialer,
        HOST,
        465,
        sending(Opening::Tls),
        Waits::new(),
        &clock,
        &timer,
    );
    assert_eq!(timer.ran(work).unwrap().unwrap().code(), 250);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_reply_waits_from_when_the_client_spoke_across_every_read_of_it() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250 smtp.example.org\r\n")
        .expects("MAIL FROM:<releases@example.org>\r\n")
        .answers_at("250 2.1.0", MINUTE * 3, &timer)
        .silent();
    let dialer = ScriptedDialer::default().opening(&tls(), stream);
    let work = deliver(
        &dialer,
        HOST,
        465,
        sending(Opening::Tls),
        Waits::new(),
        &clock,
        &timer,
    );
    let error = timer.ran(work).unwrap().unwrap_err();
    assert_eq!(error.unanswered(), Some(UnansweredKind::TimedOut));
    assert_eq!(error.stage(), Some(Stage::Mail));
    assert_eq!(
        clock.now().duration_since(Timestamp::UNIX_EPOCH),
        jiff::SignedDuration::from_mins(5)
    );
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn silence_after_the_message_is_waited_for_ten_minutes_and_may_have_delivered_it() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250 smtp.example.org\r\n")
        .expects("MAIL FROM:<releases@example.org>\r\n")
        .answers("250 ok\r\n")
        .expects("RCPT TO:<ops@example.org>\r\n")
        .answers("250 ok\r\n")
        .expects("DATA\r\n")
        .answers("354 go ahead\r\n")
        .expects(DATA)
        .silent();
    let dialer = ScriptedDialer::default().opening(&tls(), stream);
    let (outcome, took) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
    let error = outcome.unwrap_err();
    assert_eq!(error.stage(), Some(Stage::Message));
    assert_eq!(error.unanswered(), Some(UnansweredKind::TimedOut));
    assert!(error.perhaps_delivered());
    assert_eq!(took, Duration::from_mins(10));
    assert_eq!(dialer.transcript().last().unwrap(), "CLOSE");
    assert_eq!(dialer.finish(), Ok(()));
}

/// A TLS session's lines after the greeting, each with its answer and the
/// stage it is answered at.
const LINES: [(&str, &str, Stage); 5] = [
    (EHLO, "250 smtp.example.org\r\n", Stage::Hello),
    (
        "MAIL FROM:<releases@example.org>\r\n",
        "250 ok\r\n",
        Stage::Mail,
    ),
    (
        "RCPT TO:<ops@example.org>\r\n",
        "250 ok\r\n",
        Stage::Recipient,
    ),
    ("DATA\r\n", "354 go ahead\r\n", Stage::Data),
    (DATA, "250 ok\r\n", Stage::Message),
];

/// A TLS session's server, which falls silent where it is to answer at
/// `stage`.
fn silent_at(stage: Stage) -> ScriptedStream {
    if stage == Stage::Greeting {
        return ScriptedStream::default().silent();
    }
    let mut stream = ScriptedStream::default().answers(GREETING);
    for (line, answer, at) in LINES {
        stream = stream.expects(line);
        if at == stage {
            return stream.silent();
        }
        stream = stream.answers(answer);
    }
    stream
}

#[test]
fn every_stage_waits_as_long_as_its_waits_say() {
    let waits = Waits::new()
        .greeting(SECOND)
        .command(SECOND * 2)
        .mail(SECOND * 3)
        .recipient(SECOND * 4)
        .data(SECOND * 5)
        .end(SECOND * 6);
    let starttls = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250-smtp.example.org\r\n250 STARTTLS\r\n")
        .expects("STARTTLS\r\n")
        .silent();
    let auth = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers(OFFER)
        .expects("AUTH PLAIN AHNlbmRlcgBzZWNyZXQ=\r\n")
        .silent();
    let cases = [
        (
            silent_at(Stage::Greeting),
            sending(Opening::Tls),
            Stage::Greeting,
            SECOND,
        ),
        (
            silent_at(Stage::Hello),
            sending(Opening::Tls),
            Stage::Hello,
            SECOND * 2,
        ),
        (
            starttls,
            sending(Opening::StartTls),
            Stage::StartTls,
            SECOND * 2,
        ),
        (auth, signing_in(Opening::Tls), Stage::Auth, SECOND * 2),
        (
            silent_at(Stage::Mail),
            sending(Opening::Tls),
            Stage::Mail,
            SECOND * 3,
        ),
        (
            silent_at(Stage::Recipient),
            sending(Opening::Tls),
            Stage::Recipient,
            SECOND * 4,
        ),
        (
            silent_at(Stage::Data),
            sending(Opening::Tls),
            Stage::Data,
            SECOND * 5,
        ),
        (
            silent_at(Stage::Message),
            sending(Opening::Tls),
            Stage::Message,
            SECOND * 6,
        ),
    ];
    for (stream, dialogue, stage, wait) in cases {
        let (dial, port) = if dialogue.opening() == Opening::Tls {
            (tls(), 465)
        } else {
            (plain(587), 587)
        };
        let dialer = ScriptedDialer::default().opening(&dial, stream);
        let (outcome, took) = delivered(&dialer, port, dialogue, waits);
        let error = outcome.unwrap_err();
        assert_eq!(error.stage(), Some(stage), "{stage:?}");
        assert_eq!(
            error.unanswered(),
            Some(UnansweredKind::TimedOut),
            "{stage:?}"
        );
        assert_eq!(took, wait, "{stage:?}");
        assert_eq!(dialer.finish(), Ok(()), "{stage:?}");
    }
}

#[test]
fn a_connection_closed_before_its_reply_is_broken() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .closes();
    let dialer = ScriptedDialer::default().opening(&tls(), stream);
    let (outcome, _) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
    let error = outcome.unwrap_err();
    assert_eq!(error.unanswered(), Some(UnansweredKind::Broken));
    assert_eq!(error.stage(), Some(Stage::Hello));
    assert_eq!(
        error.connection().unwrap().reason(),
        "the server closed the connection before its reply"
    );
    assert_eq!(dialer.transcript().last().unwrap(), "CLOSE");
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_connection_that_breaks_while_written_to_or_read_from_says_so() {
    for broken_at_write in [true, false] {
        let mut stream = ScriptedStream::default().answers(GREETING);
        stream = if broken_at_write {
            stream.breaks(UnansweredKind::Broken)
        } else {
            stream.expects(EHLO).breaks(UnansweredKind::Broken)
        };
        let dialer = ScriptedDialer::default().opening(&tls(), stream);
        let (outcome, _) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
        let error = outcome.unwrap_err();
        assert_eq!(error.unanswered(), Some(UnansweredKind::Broken));
        assert_eq!(error.stage(), Some(Stage::Hello));
        assert_eq!(dialer.finish(), Ok(()));
    }
}

#[test]
fn bytes_after_the_answer_to_starttls_end_the_session_without_a_word() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250-smtp.example.org\r\n250 STARTTLS\r\n")
        .expects("STARTTLS\r\n")
        .answers("220 go ahead\r\n250 injected\r\n");
    let dialer = ScriptedDialer::default().opening(&plain(587), stream);
    let (outcome, _) = delivered(&dialer, 587, sending(Opening::StartTls), Waits::new());
    assert_eq!(outcome.unwrap_err().reason(), Kind::Injected);
    assert_eq!(dialer.transcript().last().unwrap(), "CLOSE");
    assert!(!dialer.transcript().iter().any(|line| line.contains("QUIT")));
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn bytes_received_ahead_of_tls_in_a_read_of_their_own_are_refused_by_the_connection() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250-smtp.example.org\r\n250 STARTTLS\r\n")
        .expects("STARTTLS\r\n")
        .answers("220 go ahead\r\n")
        .ahead("250 injected\r\n");
    let dialer = ScriptedDialer::default().opening(&plain(587), stream);
    let (outcome, _) = delivered(&dialer, 587, sending(Opening::StartTls), Waits::new());
    let error = outcome.unwrap_err();
    assert_eq!(error.unanswered(), Some(UnansweredKind::Broken));
    assert_eq!(error.stage(), Some(Stage::StartTls));
    assert_eq!(dialer.transcript().last().unwrap(), "CLOSE");
    // What came ahead is refused unread, and is all that is left.
    assert_eq!(
        dialer.finish().unwrap_err().to_string(),
        "what was asked is not what was scripted\n- scripted, and not asked: S: 250 injected"
    );
}

#[test]
fn a_refusal_ends_the_session_with_quit_whatever_quit_is_answered_with() {
    let endings: [fn(ScriptedStream) -> ScriptedStream; 6] = [
        |stream| stream.expects("QUIT\r\n").answers("221 bye\r\n"),
        |stream| {
            let stream = stream.expects("QUIT\r\n").answers("221-bye\r\n");
            stream.answers("221 now\r\n")
        },
        |stream| stream.expects("QUIT\r\n").answers("nonsense\r\n"),
        |stream| stream.expects("QUIT\r\n").closes(),
        |stream| stream.expects("QUIT\r\n").silent(),
        |stream| stream.breaks(UnansweredKind::Broken),
    ];
    for (case, ending) in endings.into_iter().enumerate() {
        let stream = ScriptedStream::default()
            .answers(GREETING)
            .expects(EHLO)
            .answers("250 smtp.example.org\r\n")
            .expects("MAIL FROM:<releases@example.org>\r\n")
            .answers("550 5.7.1 no\r\n");
        let dialer = ScriptedDialer::default().opening(&tls(), ending(stream));
        let (outcome, took) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
        let error = outcome.unwrap_err();
        assert_eq!(error.reason(), Kind::Refused, "{case}");
        assert_eq!(error.stage(), Some(Stage::Mail), "{case}");
        assert_eq!(error.code(), Some(550), "{case}");
        let waited = if case == 4 { MINUTE } else { Duration::ZERO };
        assert_eq!(took, waited, "{case}");
        assert_eq!(dialer.transcript().last().unwrap(), "CLOSE", "{case}");
        assert_eq!(dialer.finish(), Ok(()), "{case}");
    }
}

#[test]
fn quit_and_the_close_are_given_up_on_together_after_the_wait_for_quit() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers("250 smtp.example.org\r\n")
        .expects("MAIL FROM:<releases@example.org>\r\n")
        .answers("421 4.3.2 busy\r\n")
        .expects("QUIT\r\n")
        .answers("221-bye\r\n")
        .silent();
    let dialer = ScriptedDialer::default().opening(&tls(), stream);
    let waits = Waits::new().quit(SECOND * 7);
    let (outcome, took) = delivered(&dialer, 465, sending(Opening::Tls), waits);
    assert!(outcome.unwrap_err().transient());
    assert_eq!(took, SECOND * 7);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_place_that_cannot_be_reached_or_is_no_place_is_unanswered_before_any_stage() {
    let dialer = ScriptedDialer::default().unreached(&tls());
    let (outcome, _) = delivered(&dialer, 465, sending(Opening::Tls), Waits::new());
    let error = outcome.unwrap_err();
    assert_eq!(error.unanswered(), Some(UnansweredKind::Unconnected));
    assert_eq!(error.stage(), None);
    assert_eq!(dialer.finish(), Ok(()));

    let dialer = ScriptedDialer::default();
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    for (host, port) in [("not a host", 25), (HOST, 0)] {
        let work = deliver(
            &dialer,
            host,
            port,
            sending(Opening::Plain),
            Waits::new(),
            &clock,
            &timer,
        );
        let error = timer.ran(work).unwrap().unwrap_err();
        assert_eq!(error.unanswered(), Some(UnansweredKind::Refused));
        assert_eq!(error.stage(), None);
        assert!(!error.to_string().contains("not a host"));
    }
    assert_eq!(dialer.dialed(), []);
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_dialogue_that_may_sign_in_plain_dials_a_connection_that_allows_it() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers(OFFER)
        .expects("AUTH PLAIN AHNlbmRlcgBzZWNyZXQ=\r\n")
        .answers("235 ok\r\n");
    let dialer = ScriptedDialer::default().opening(&plain(25), bye(takes(stream)));
    let dialogue = signing_in(Opening::Plain).cleartext_allowed();
    let (outcome, _) = delivered(&dialer, 25, dialogue, Waits::new());
    assert_eq!(outcome.unwrap().code(), 250);
    assert!(dialer.dialed()[0].allows_cleartext());
    assert!(!dialer.dialed()[0].opens_secured());
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_dialogue_that_may_not_sign_in_plain_writes_no_credential_over_it() {
    let stream = ScriptedStream::default()
        .answers(GREETING)
        .expects(EHLO)
        .answers(OFFER);
    let dialer = ScriptedDialer::default().opening(&plain(25), bye(stream));
    let (outcome, _) = delivered(&dialer, 25, signing_in(Opening::Plain), Waits::new());
    let error = outcome.unwrap_err();
    assert_eq!(error.reason(), Kind::Cleartext);
    assert!(!dialer.dialed()[0].allows_cleartext());
    assert_eq!(dialer.finish(), Ok(()));
}

/// A dialer whose connections are held to the rule a policy holds them to,
/// and write nothing after `stalls` writes.
struct Held {
    dialer: ScriptedDialer,
    stalls: usize,
}

/// A connection that writes nothing after a number of writes.
struct Stalling {
    inner: Box<dyn DynStream>,
    left: usize,
}

impl Stream for Stalling {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, SocketError> {
        self.inner.read(buffer).await
    }

    async fn write(&mut self, text: SecretText) -> Result<(), SocketError> {
        if self.left == 0 {
            return pending().await;
        }
        self.left = self.left.saturating_sub(1);
        self.inner.write(text).await
    }

    async fn start_tls(&mut self) -> Result<(), SocketError> {
        self.inner.start_tls().await
    }

    fn secured(&self) -> bool {
        self.inner.secured()
    }

    async fn close(&mut self) {
        self.inner.close().await;
    }
}

impl Dialer for Held {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, SocketError> {
        let inner = self.dialer.dial(dial).await?;
        Ok(Box::new(Stalling {
            inner,
            left: self.stalls,
        }))
    }
}

#[test]
fn a_message_is_written_a_block_at_a_time_each_within_its_wait() {
    let line = format!("{}\r\n", "x".repeat(998));
    let message = format!("Subject: big\r\n\r\n{}", line.repeat(100));
    let data = stuffed(&message).unwrap();
    let parts = blocks(&data);
    assert_eq!(parts.len(), 2);
    assert!(
        parts
            .iter()
            .all(|block| block.len() <= MOST_BLOCK_BYTES && block.ends_with("\r\n"))
    );
    assert_eq!(parts.concat(), data);
    let mut stream = ScriptedStream::default().answers(GREETING);
    for (line, answer, at) in LINES {
        if at == Stage::Message {
            break;
        }
        stream = stream.expects(line).answers(answer);
    }
    let stream = stream.expects(parts[0]);
    let dialogue = Dialogue::sending("client.example.org", Opening::Tls, envelope(), &message);
    let dialer = Held {
        dialer: ScriptedDialer::default().opening(&tls(), stream),
        stalls: 5,
    };
    let waits = Waits::new().block(SECOND * 9);
    let (outcome, took) = delivered(&dialer, 465, dialogue.unwrap(), waits);
    let error = outcome.unwrap_err();
    assert_eq!(error.stage(), Some(Stage::Message));
    assert_eq!(error.unanswered(), Some(UnansweredKind::TimedOut));
    assert!(!error.perhaps_delivered());
    assert_eq!(took, SECOND * 9);
    assert_eq!(dialer.dialer.finish(), Ok(()));
}

#[test]
fn a_block_is_cut_where_a_line_ends_and_a_line_longer_than_one_stands_alone() {
    assert_eq!(blocks(""), Vec::<&str>::new());
    assert_eq!(blocks(".\r\n"), [".\r\n"]);
    let long = "y".repeat(MOST_BLOCK_BYTES + 1);
    let data = format!("a\r\n{long}\r\nb\r\n");
    assert_eq!(
        blocks(&data),
        [
            "a\r\n".to_owned(),
            format!("{long}\r\n"),
            "b\r\n".to_owned()
        ]
    );
    let exact = format!("{}\r\n", "z".repeat(MOST_BLOCK_BYTES - 2));
    assert_eq!(blocks(&format!("{exact}.\r\n")), [exact.as_str(), ".\r\n"]);
    // Lines that fill a block to its last byte are one block.
    let filling = format!("a\r\n{}\r\n", "z".repeat(MOST_BLOCK_BYTES - 5));
    assert_eq!(
        blocks(&format!("{filling}.\r\n")),
        [filling.as_str(), ".\r\n"]
    );
    // A line longer than a block that comes first has no empty block
    // before it.
    let first = format!("{long}\r\n");
    assert_eq!(blocks(&first), [first.as_str()]);
}

#[test]
fn a_read_takes_8_kib_at_most_and_a_block_64() {
    assert_eq!(MOST_READ, 8_192);
    assert_eq!(MOST_BLOCK_BYTES, 65_536);
}

#[test]
fn the_waits_are_rfc_5321s_and_lowered_together() {
    let waits = Waits::new();
    assert_eq!(waits, Waits::default());
    assert_eq!(waits.of(Stage::Greeting), MINUTE * 5);
    assert_eq!(waits.of(Stage::Hello), MINUTE * 5);
    assert_eq!(waits.of(Stage::StartTls), MINUTE * 5);
    assert_eq!(waits.of(Stage::Auth), MINUTE * 5);
    assert_eq!(waits.of(Stage::Mail), MINUTE * 5);
    assert_eq!(waits.of(Stage::Recipient), MINUTE * 5);
    assert_eq!(waits.of(Stage::Data), MINUTE * 2);
    assert_eq!(waits.of(Stage::Message), MINUTE * 10);
    assert_eq!(waits.block, MINUTE * 3);
    assert_eq!(waits.quit, MINUTE);
    let lowered = waits.data(SECOND).at_most(SECOND * 30);
    assert_eq!(lowered.of(Stage::Message), SECOND * 30);
    assert_eq!(lowered.of(Stage::Data), SECOND);
    assert_eq!(lowered.block, SECOND * 30);
    assert_eq!(lowered.quit, SECOND * 30);
    assert_eq!(lowered.greeting, SECOND * 30);
    assert_eq!(lowered.command, SECOND * 30);
    assert_eq!(lowered.mail, SECOND * 30);
    assert_eq!(lowered.recipient, SECOND * 30);
}

#[test]
fn a_delivery_can_be_handed_to_another_thread() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let dialer = ScriptedDialer::default();
    drop(sendable(deliver(
        &dialer,
        HOST,
        25,
        sending(Opening::Plain),
        Waits::new(),
        &clock,
        &timer,
    )));
    let dynamic: &dyn lunarlight_socket::DynDialer = &dialer;
    drop(sendable(deliver(
        dynamic,
        HOST,
        25,
        sending(Opening::Plain),
        Waits::new(),
        &clock,
        &timer,
    )));
    assert_eq!(dialer.finish(), Ok(()));
}

/// A dialogue that signs in with a password bound to `hosts`.
fn bound_to(hosts: &[&str], opening: Opening) -> Dialogue {
    let password: Secret<String> = Secret::named("PASSWORD", "secret".to_owned());
    let auth = Auth::plain("sender", password.only_to(hosts).unwrap()).unwrap();
    sending(opening).signing_in(auth)
}

/// The kind of the refusal a delivery ended with for a bound credential,
/// and the secret and the host it names.
fn misdirected(outcome: Result<Reply, Error>) -> Option<(String, Option<String>, Option<String>)> {
    let error = outcome.unwrap_err();
    let refused = error.connection()?.misdirected()?;
    Some((
        refused.kind().to_owned(),
        refused.secret().map(str::to_owned),
        refused.host().map(str::to_owned),
    ))
}

/// Nothing is dialed: the dialer here opens nothing, and is not asked.
#[test]
fn a_bound_credential_signs_in_to_no_other_host() {
    for opening in [Opening::Tls, Opening::StartTls] {
        let dialer = ScriptedDialer::default();
        let dialogue = bound_to(&["mail.example.org"], opening);
        let (outcome, took) = delivered(&dialer, 465, dialogue, Waits::default());
        assert_eq!(took, Duration::ZERO);
        assert!(dialer.transcript().is_empty(), "{dialer:?}");
        assert_eq!(dialer.finish(), Ok(()));
        let error = outcome.clone().unwrap_err();
        assert_eq!(error.unanswered(), Some(UnansweredKind::Refused));
        assert_eq!(
            misdirected(outcome),
            Some((
                "unlisted".to_owned(),
                Some("PASSWORD".to_owned()),
                Some(HOST.to_owned())
            ))
        );
    }
}

/// A connection that stays plain is no place for a credential bound to
/// TLS, though the dialogue allows cleartext, and nothing is dialed; one
/// whose binding takes a plain connection is dialed.
#[test]
fn a_bound_credential_is_not_written_to_a_plain_connection() {
    let dialer = ScriptedDialer::default();
    let dialogue = bound_to(&[HOST], Opening::Plain).cleartext_allowed();
    let (outcome, _) = delivered(&dialer, 25, dialogue, Waits::default());
    let refused = misdirected(outcome).unwrap();
    assert_eq!(refused.0, "plain");
    assert_eq!(dialer.finish(), Ok(()));

    let password: Secret<String> = Secret::named("PASSWORD", "secret".to_owned());
    let taking = lunarlight_secret::Bound::new([HOST]).unwrap().over_plain();
    let auth = Auth::plain("sender", password.bound_to(taking)).unwrap();
    let dialogue = sending(Opening::Plain).signing_in(auth).cleartext_allowed();
    let dialer = ScriptedDialer::default().unreached(&plain(25));
    let (outcome, _) = delivered(&dialer, 25, dialogue, Waits::default());
    assert_eq!(misdirected(outcome), None);
    assert_eq!(dialer.finish(), Ok(()));
}

/// To its own host the dial is made, by TLS or turned to it: the dialer
/// here reaches nothing, so what ends the delivery is the dialer's word.
#[test]
fn a_bound_credential_signs_in_to_its_host() {
    for (opening, dial) in [(Opening::Tls, tls()), (Opening::StartTls, plain(465))] {
        let dialer = ScriptedDialer::default().unreached(&dial);
        let dialogue = bound_to(&[HOST, "mail.example.org"], opening);
        let (outcome, _) = delivered(&dialer, 465, dialogue, Waits::default());
        assert_eq!(dialer.finish(), Ok(()));
        assert_eq!(misdirected(outcome), None);
    }
    // And a credential bound to nothing goes where it is sent.
    let dialer = ScriptedDialer::default().unreached(&tls());
    let (outcome, _) = delivered(&dialer, 465, signing_in(Opening::Tls), Waits::default());
    assert_eq!(misdirected(outcome), None);
    assert_eq!(dialer.finish(), Ok(()));
}

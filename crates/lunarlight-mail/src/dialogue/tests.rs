use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_secret::Secret;

use super::*;
use crate::address::Address;

const GREETED: &str = "220 smtp.example.org ESMTP\r\n";
const OFFERS: &str = "250-smtp.example.org\r\n250-AUTH PLAIN LOGIN XOAUTH2\r\n250 8BITMIME\r\n";
const OK: &str = "250 2.0.0 ok\r\n";
const MESSAGE: &str = "Subject: hi\r\n\r\n.hidden\r\nbody\r\n";

/// How a scripted session ended: with a step to quit, or with an error
/// that closes the connection.
type Ended = Result<Result<Reply, Error>, Error>;

fn password() -> Secret<String> {
    Secret::named("SMTP_PASSWORD", "hunter2")
}

fn plain() -> Auth {
    Auth::plain("sender", password()).unwrap()
}

fn envelope(to: &[&str]) -> Envelope {
    Envelope::new(
        Address::parse("releases@example.org").unwrap(),
        to.iter()
            .map(|to| Address::parse_utf8(to).unwrap())
            .collect(),
    )
    .unwrap()
}

fn sending(opening: Opening) -> Dialogue {
    Dialogue::sending(
        "client.example.org",
        opening,
        envelope(&["team@example.org", "ops@example.org"]),
        MESSAGE,
    )
    .unwrap()
}

/// What the client said and how the session ended, each of `server`'s
/// pieces handed over after the client spoke, as a server answers.
fn run(mut dialogue: Dialogue, server: &[&str]) -> (Vec<String>, Ended) {
    let mut said = Vec::new();
    for piece in server {
        let mut step = match dialogue.receive(piece.as_bytes()) {
            Ok(step) => step,
            Err(error) => return (said, Err(error)),
        };
        loop {
            match step {
                Step::Receive => break,
                Step::Send(line) => {
                    said.push(format!("C: {}", line.expose().as_str()));
                    break;
                }
                Step::StartTls => {
                    said.push("TLS".to_owned());
                    step = dialogue.secured().unwrap();
                }
                Step::Quit(ended) => {
                    said.push(format!("C: {QUIT}"));
                    return (said, Ok(ended));
                }
            }
        }
    }
    panic!("the server closed the connection before the session ended: {said:?}");
}

fn refusal(ended: &Ended) -> &Error {
    ended.as_ref().unwrap().as_ref().unwrap_err()
}

fn decoded(line: &str, prefix: &str) -> Vec<u8> {
    let encoded = line.strip_prefix(prefix).unwrap().trim_end();
    decode_base64(encoded).unwrap()
}

#[test]
fn a_message_goes_over_tls_signed_in_with_its_password_to_every_recipient() {
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(plain()),
        &[
            GREETED,
            OFFERS,
            "235 2.7.0\r\n",
            OK,
            OK,
            OK,
            "354 go\r\n",
            "250 2.0.0 queued as 1A\r\n",
        ],
    );
    let last = ended.unwrap().unwrap();
    assert_eq!(last.code(), 250);
    assert_eq!(last.lines(), ["2.0.0 queued as 1A"]);
    assert_eq!(said[0], "C: EHLO client.example.org\r\n");
    assert_eq!(decoded(&said[1], "C: AUTH PLAIN "), b"\0sender\0hunter2");
    assert_eq!(
        said[2..],
        [
            "C: MAIL FROM:<releases@example.org>\r\n",
            "C: RCPT TO:<team@example.org>\r\n",
            "C: RCPT TO:<ops@example.org>\r\n",
            "C: DATA\r\n",
            "C: Subject: hi\r\n\r\n..hidden\r\nbody\r\n.\r\n",
            "C: QUIT\r\n",
        ]
    );
}

#[test]
fn starttls_is_required_where_named_and_the_client_greets_again_after_it() {
    let upgraded = "250-smtp.example.org\r\n250-STARTTLS\r\n250 AUTH PLAIN\r\n";
    let (said, ended) = run(
        sending(Opening::StartTls).signing_in(plain()),
        &[
            GREETED,
            upgraded,
            "220 2.0.0 go\r\n",
            OFFERS,
            "235 2.7.0\r\n",
            OK,
            OK,
            OK,
            "354\r\n",
            OK,
        ],
    );
    assert_eq!(ended.unwrap().unwrap().code(), 250);
    assert_eq!(
        said[..4],
        [
            "C: EHLO client.example.org\r\n",
            "C: STARTTLS\r\n",
            "TLS",
            "C: EHLO client.example.org\r\n"
        ]
    );
    assert!(said[4].starts_with("C: AUTH PLAIN "), "{}", said[4]);

    let stripped = "250-smtp.example.org\r\n250 AUTH PLAIN LOGIN\r\n";
    let (said, ended) = run(
        sending(Opening::StartTls).signing_in(plain()),
        &[GREETED, stripped],
    );
    assert_eq!(refusal(&ended).reason(), Kind::NoStartTls);
    assert_eq!(said, ["C: EHLO client.example.org\r\n", "C: QUIT\r\n"]);
}

#[test]
fn a_starttls_refused_names_its_stage() {
    let upgraded = "250-smtp.example.org\r\n250 STARTTLS\r\n";
    let (_, ended) = run(
        sending(Opening::StartTls),
        &[GREETED, upgraded, "454 4.7.0 TLS not available\r\n"],
    );
    let error = refusal(&ended);
    assert_eq!(
        (error.reason(), error.stage(), error.code()),
        (Kind::Transient, Some(Stage::StartTls), Some(454))
    );
}

#[test]
fn login_sends_its_user_name_and_password_each_when_asked() {
    let login = Auth::login("sender", password()).unwrap();
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(login),
        &[
            GREETED,
            OFFERS,
            "334 VXNlcm5hbWU6\r\n",
            "334 UGFzc3dvcmQ6\r\n",
            "235\r\n",
            OK,
            OK,
            OK,
            "354\r\n",
            OK,
        ],
    );
    assert!(ended.unwrap().is_ok());
    assert_eq!(said[1], "C: AUTH LOGIN\r\n");
    assert_eq!(decoded(&said[2], "C: "), b"sender");
    assert_eq!(decoded(&said[3], "C: "), b"hunter2");
    assert_eq!(said[4], "C: MAIL FROM:<releases@example.org>\r\n");
}

#[test]
fn a_login_taken_at_once_or_refused_at_any_step_is_read_as_such() {
    let login = || Auth::login("sender", password()).unwrap();
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(login()),
        &[GREETED, OFFERS, "235\r\n", "550 no\r\n"],
    );
    assert_eq!(said[2], "C: MAIL FROM:<releases@example.org>\r\n");
    assert_eq!(refusal(&ended).stage(), Some(Stage::Mail));
    let (_, ended) = run(
        sending(Opening::Tls).signing_in(login()),
        &[GREETED, OFFERS, "334 VXNlcm5hbWU6\r\n", "535 5.7.8 no\r\n"],
    );
    assert_eq!(refusal(&ended).stage(), Some(Stage::Auth));
    assert_eq!(refusal(&ended).enhanced(), Some("5.7.8"));
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(login()),
        &[GREETED, OFFERS, "535 5.7.8 no\r\n"],
    );
    assert!(
        said.iter().all(|line| !line.contains("MAIL FROM")),
        "{said:?}"
    );
    assert_eq!(refusal(&ended).stage(), Some(Stage::Auth));
    assert_eq!(refusal(&ended).code(), Some(535));
}

#[test]
fn xoauth2_answers_a_refused_token_with_an_empty_line_and_reads_the_refusal() {
    let auth = Auth::xoauth2("sender@example.org", Secret::new("ya29.token")).unwrap();
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(auth.clone()),
        &[
            GREETED,
            OFFERS,
            "334 eyJzdGF0dXMiOiI0MDEifQ==\r\n",
            "535 5.7.8 bad\r\n",
        ],
    );
    assert_eq!(
        decoded(&said[1], "C: AUTH XOAUTH2 "),
        b"user=sender@example.org\x01auth=Bearer ya29.token\x01\x01"
    );
    assert_eq!(said[2], "C: \r\n");
    let error = refusal(&ended);
    assert_eq!((error.reason(), error.code()), (Kind::Refused, Some(535)));
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(auth),
        &[GREETED, OFFERS, "235 2.7.0\r\n", "451 later\r\n"],
    );
    assert_eq!(said[2], "C: MAIL FROM:<releases@example.org>\r\n");
    assert!(refusal(&ended).transient());
}

#[test]
fn a_refused_sign_in_is_named_by_its_codes_alone_and_nothing_is_sent() {
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(plain()),
        &[GREETED, OFFERS, "535 5.7.8 bad credentials for sender\r\n"],
    );
    let error = refusal(&ended);
    assert_eq!(error.reason(), Kind::Refused);
    assert_eq!(error.stage(), Some(Stage::Auth));
    assert!(!error.to_string().contains("sender"), "{error}");
    assert!(!format!("{error:?}").contains("bad credentials"));
    assert_eq!(said.last().map(String::as_str), Some("C: QUIT\r\n"));
    assert!(!said.iter().any(|line| line.starts_with("C: MAIL")));

    let unoffered = "250-smtp.example.org\r\n250 AUTH CRAM-MD5\r\n";
    let (_, ended) = run(
        sending(Opening::Tls).signing_in(plain()),
        &[GREETED, unoffered],
    );
    assert_eq!(refusal(&ended).reason(), Kind::NoMechanism);
    let offered_with_equals = "250-smtp.example.org\r\n250 AUTH=PLAIN\r\n";
    let (said, _) = run(
        sending(Opening::Tls).signing_in(plain()),
        &[GREETED, offered_with_equals, "535\r\n"],
    );
    assert!(said[1].starts_with("C: AUTH PLAIN "));
}

#[test]
fn a_server_asking_again_after_the_password_is_refused_rather_than_answered_forever() {
    let login = Auth::login("sender", password()).unwrap();
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(login),
        &[GREETED, OFFERS, "334 \r\n", "334 \r\n", "334 \r\n"],
    );
    let error = refusal(&ended);
    assert_eq!(
        (error.stage(), error.code()),
        (Some(Stage::Auth), Some(334))
    );
    assert_eq!(said.len(), 5, "{said:?}");
}

#[test]
fn a_recipient_refused_stops_the_message_naming_its_place_and_a_transient_one_waits() {
    let (said, ended) = run(
        sending(Opening::Tls).signing_in(plain()),
        &[
            GREETED,
            OFFERS,
            "235\r\n",
            OK,
            OK,
            "550 5.1.1 no such user ops@example.org\r\n",
        ],
    );
    let error = refusal(&ended);
    assert_eq!(error.reason(), Kind::Refused);
    assert_eq!(error.recipient(), Some(1));
    assert_eq!(error.stage(), Some(Stage::Recipient));
    assert!(!error.to_string().contains("ops@"), "{error}");
    assert!(!said.iter().any(|line| line == "C: DATA\r\n"));
    let (_, ended) = run(
        sending(Opening::Tls).signing_in(plain()),
        &[GREETED, OFFERS, "235\r\n", OK, "451 4.7.1 later\r\n"],
    );
    let error = refusal(&ended);
    assert!(error.transient());
    assert_eq!(error.recipient(), Some(0));
    let (said, ended) = run(
        sending(Opening::Tls),
        &[GREETED, OFFERS, OK, "251 forwarded\r\n", OK, "354\r\n", OK],
    );
    assert!(ended.unwrap().is_ok());
    assert!(said.contains(&"C: DATA\r\n".to_owned()));
}

#[test]
fn each_stage_s_refusal_is_named_by_it() {
    for (server, stage) in [
        (&["554 no service\r\n"][..], Stage::Greeting),
        (&[GREETED, "502 no EHLO\r\n"], Stage::Hello),
        (&[GREETED, OFFERS, "550 no\r\n"], Stage::Mail),
        (&[GREETED, OFFERS, OK, OK, OK, "554 no\r\n"], Stage::Data),
        (
            &[GREETED, OFFERS, OK, OK, OK, "354\r\n", "552 too big\r\n"],
            Stage::Message,
        ),
    ] {
        let (_, ended) = run(sending(Opening::Tls), server);
        let error = refusal(&ended);
        assert_eq!(error.stage(), Some(stage), "{server:?}");
        assert_eq!(error.reason(), Kind::Refused);
    }
}

#[test]
fn a_server_bounding_messages_or_lacking_smtputf8_is_refused_before_mail_from() {
    let sized = |most: usize| format!("250-smtp.example.org\r\n250 SIZE {most}\r\n");
    let length = MESSAGE.len();
    let (said, ended) = run(sending(Opening::Tls), &[GREETED, &sized(length - 1)]);
    let error = refusal(&ended);
    assert_eq!(error.reason(), Kind::TooLarge);
    assert_eq!(error.sizes(), Some((length, length - 1)));
    assert!(!said.iter().any(|line| line.starts_with("C: MAIL")));
    let (said, _) = run(sending(Opening::Tls), &[GREETED, &sized(length), "500\r\n"]);
    assert_eq!(
        said[1],
        format!("C: MAIL FROM:<releases@example.org> SIZE={length}\r\n")
    );
    for unbounded in [
        sized(0),
        "250-x\r\n250 SIZE\r\n".to_owned(),
        "250-x\r\n250 SIZE many\r\n".to_owned(),
    ] {
        let (said, _) = run(sending(Opening::Tls), &[GREETED, &unbounded, "500\r\n"]);
        assert_eq!(said[1], "C: MAIL FROM:<releases@example.org>\r\n");
    }

    let utf8 = || {
        Dialogue::sending(
            "client.example.org",
            Opening::Tls,
            envelope(&["jörg@example.org"]),
            MESSAGE,
        )
        .unwrap()
    };
    let (said, ended) = run(utf8(), &[GREETED, OFFERS]);
    assert_eq!(refusal(&ended).reason(), Kind::NoSmtpUtf8);
    assert_eq!(said.len(), 2);
    let offered = "250-smtp.example.org\r\n250 SMTPUTF8\r\n";
    let (said, _) = run(utf8(), &[GREETED, offered, "500\r\n"]);
    assert_eq!(said[1], "C: MAIL FROM:<releases@example.org> SMTPUTF8\r\n");
    assert_eq!(said[2], "C: QUIT\r\n");
}

#[test]
fn bytes_after_the_answer_to_starttls_before_tls_began_end_the_session_unsecured() {
    let starttls = "250-smtp.example.org\r\n250-STARTTLS\r\n250 AUTH PLAIN\r\n";
    let mut dialogue = sending(Opening::StartTls).signing_in(plain());
    let (said, ended) = run(
        dialogue.clone(),
        &[GREETED, starttls, "220 ready\r\n250 injected\r\n"],
    );
    assert_eq!(ended.unwrap_err().reason(), Kind::Injected);
    assert_eq!(said, ["C: EHLO client.example.org\r\n", "C: STARTTLS\r\n"]);
    let (_, ended) = run(dialogue.clone(), &[GREETED, starttls, "220 ready\r\n2"]);
    assert_eq!(ended.unwrap_err().reason(), Kind::Injected);

    dialogue.receive(GREETED.as_bytes()).unwrap();
    dialogue.receive(starttls.as_bytes()).unwrap();
    assert_eq!(dialogue.receive(b"220 go\r\n"), Ok(Step::StartTls));
    assert_eq!(
        dialogue.receive(b"250 more\r\n").unwrap_err().reason(),
        Kind::Unasked
    );
}

#[test]
fn a_reply_out_of_turn_ends_the_session_and_one_after_a_refusal_does_not_matter() {
    let (said, ended) = run(sending(Opening::Tls), &[&format!("{GREETED}{OFFERS}")]);
    assert_eq!(ended.unwrap_err().reason(), Kind::OutOfTurn);
    assert_eq!(said, [] as [String; 0]);
    let (_, ended) = run(sending(Opening::Tls), &["554 no\r\n250 more\r\n"]);
    assert_eq!(refusal(&ended).stage(), Some(Stage::Greeting));
}

#[test]
fn an_answer_that_is_no_smtp_reply_sends_nothing_more_and_the_dialogue_ends() {
    let mut dialogue = sending(Opening::Tls);
    assert_eq!(
        dialogue
            .receive(b"HTTP/1.1 400 Bad Request\r\n")
            .unwrap_err()
            .reason(),
        Kind::UnreadableReply
    );
    assert_eq!(
        dialogue.receive(GREETED.as_bytes()).unwrap_err().reason(),
        Kind::Unasked
    );
    assert_eq!(dialogue.secured().unwrap_err().reason(), Kind::Unasked);
    let mut fresh = sending(Opening::Tls);
    assert_eq!(fresh.receive(b"220 par"), Ok(Step::Receive));
    assert_eq!(fresh.secured().unwrap_err().reason(), Kind::Unasked);
}

#[test]
fn a_session_that_quit_takes_nothing_more() {
    let mut dialogue = sending(Opening::Tls);
    assert!(matches!(
        dialogue.receive(b"554 no\r\n"),
        Ok(Step::Quit(Err(_)))
    ));
    assert_eq!(dialogue.awaiting(), None);
    assert_eq!(
        dialogue.receive(GREETED.as_bytes()).unwrap_err().reason(),
        Kind::Unasked
    );
}

#[test]
fn a_credential_is_not_sent_in_the_clear_unless_the_session_is_told_it_may_be() {
    let (said, ended) = run(
        sending(Opening::Plain).signing_in(plain()),
        &[GREETED, OFFERS],
    );
    let error = refusal(&ended);
    assert_eq!(
        (error.reason(), error.stage()),
        (Kind::Cleartext, Some(Stage::Auth))
    );
    assert!(!said.iter().any(|line| line.starts_with("C: AUTH")));
    let (said, _) = run(
        sending(Opening::Plain)
            .signing_in(plain())
            .cleartext_allowed(),
        &[GREETED, OFFERS, "535\r\n"],
    );
    assert!(said[1].starts_with("C: AUTH PLAIN "));
    let (said, _) = run(sending(Opening::Plain), &[GREETED, OFFERS, "550\r\n"]);
    assert_eq!(said[1], "C: MAIL FROM:<releases@example.org>\r\n");
}

#[test]
fn a_probe_signs_in_and_quits_before_mail_from() {
    let probe = Dialogue::probing("client.example.org", Opening::Tls).unwrap();
    let (said, ended) = run(
        probe.clone().signing_in(plain()),
        &[GREETED, OFFERS, "235 2.7.0\r\n"],
    );
    assert_eq!(ended.unwrap().unwrap().code(), 235);
    assert_eq!(said.last().map(String::as_str), Some("C: QUIT\r\n"));
    assert!(!said.iter().any(|line| line.starts_with("C: MAIL")));
    let (said, ended) = run(probe, &[GREETED, OFFERS]);
    assert_eq!(
        ended.unwrap().unwrap().lines()[1],
        "AUTH PLAIN LOGIN XOAUTH2"
    );
    assert_eq!(said, ["C: EHLO client.example.org\r\n", "C: QUIT\r\n"]);
}

#[test]
fn a_session_greets_by_a_host_name_or_an_address_literal_alone() {
    for hello in [
        "client.example.org",
        "localhost",
        "[192.0.2.1]",
        "[IPv6:2001:db8::1]",
    ] {
        assert!(Dialogue::probing(hello, Opening::Tls).is_ok(), "{hello}");
    }
    for hello in [
        "",
        "a b",
        "x\r\nRCPT TO:<v@example.org>",
        "[]",
        "[1 2]",
        "[x",
        "-a.example",
    ] {
        assert_eq!(
            Dialogue::probing(hello, Opening::Tls).unwrap_err().reason(),
            Kind::BadHello,
            "{hello:?}"
        );
    }
    assert_eq!(
        Dialogue::sending("bad hello", Opening::Tls, envelope(&["a@example.org"]), "x")
            .unwrap_err()
            .reason(),
        Kind::BadHello
    );
}

#[test]
fn a_message_is_dot_stuffed_its_last_line_ended_and_a_bare_line_end_refused() {
    assert_eq!(
        stuffed("a\r\n.b\r\n..c\r\n").unwrap(),
        "a\r\n..b\r\n...c\r\n.\r\n"
    );
    assert_eq!(stuffed("a").unwrap(), "a\r\n.\r\n");
    assert_eq!(stuffed(".").unwrap(), "..\r\n.\r\n");
    assert_eq!(stuffed("").unwrap(), ".\r\n");
    assert_eq!(stuffed("a\r\n\r\n").unwrap(), "a\r\n\r\n.\r\n");
    for bare in ["a\n.\r\n", "a\r.\r\n", "a\r\n.\n", "a\n", "\r"] {
        assert_eq!(
            stuffed(bare).unwrap_err().reason(),
            Kind::BareLineEnd,
            "{bare:?}"
        );
    }
    let longest = "x".repeat(MOST_LINE);
    assert!(stuffed(&format!("{longest}\r\n")).is_ok());
    assert_eq!(
        stuffed(&format!("{longest}x\r\n")).unwrap_err().reason(),
        Kind::LineTooLong
    );
    assert_eq!(
        Dialogue::sending(
            "a.example",
            Opening::Tls,
            envelope(&["a@example.org"]),
            "a\nb"
        )
        .unwrap_err()
        .reason(),
        Kind::BareLineEnd
    );
}

#[test]
fn each_opening_names_its_port() {
    assert_eq!(
        (
            Opening::Tls.port(),
            Opening::StartTls.port(),
            Opening::Plain.port()
        ),
        (465, 587, 25)
    );
}

#[test]
fn no_step_or_dialogue_shows_a_credential() {
    let mut dialogue = sending(Opening::Tls).signing_in(plain());
    dialogue.receive(GREETED.as_bytes()).unwrap();
    let step = dialogue.receive(OFFERS.as_bytes()).unwrap();
    let shown = format!("{step:?} {dialogue:?}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert!(
        !shown.contains(&encode_base64(b"\0sender\0hunter2")),
        "{shown}"
    );
    assert!(shown.contains("[REDACTED:SMTP_PASSWORD]"), "{shown}");
}

#[test]
fn each_step_names_what_comes_next_in_the_order_nexts_lists_them() {
    let mut replies = Replies::default();
    replies.take(OK.as_bytes());
    let reply = replies.reply().unwrap().unwrap();
    let steps = [
        Step::Receive,
        Step::Send(SecretText::plain(QUIT)),
        Step::StartTls,
        Step::Quit(Ok(reply)),
    ];
    assert_eq!(steps.map(|step| step.next()), Step::NEXTS);
    assert_eq!(Step::Quit(Err(Error::new(Kind::Refused))).next(), "quit");
}

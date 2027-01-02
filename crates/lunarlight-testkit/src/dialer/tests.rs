use std::pin::pin;
use std::task::Poll;

use lunarlight_clock::Timer as _;
use lunarlight_secret::Secret;

use super::*;
use crate::StoppedClock;
use crate::testing::finished;
use lunarlight_port::poll_once;

fn submission() -> Dial {
    Dial::plain("mail.example", 587).unwrap()
}

fn login() -> SecretText {
    SecretText::plain("AUTH PLAIN ")
        .and_secret(Secret::new("hunter2"))
        .and("\r\n")
}

fn read(stream: &mut dyn DynStream, most: usize) -> Result<Vec<u8>, SocketError> {
    let mut buffer = vec![0; most];
    let read = finished(stream.read(&mut buffer))?;
    buffer.truncate(read);
    Ok(buffer)
}

#[test]
fn an_answer_of_nothing_is_no_step_and_reads_as_no_close() {
    let timer = StoppedTimer::new(&StoppedClock::default());
    let dialer = ScriptedDialer::default().opening(
        &submission(),
        ScriptedStream::default()
            .answers("")
            .answers_at("", Duration::from_secs(1), &timer)
            .answers("220 mail.example\r\n")
            .closes(),
    );
    let mut stream = finished(dialer.dial(submission())).unwrap();
    assert_eq!(read(&mut *stream, 64).unwrap(), b"220 mail.example\r\n");
    assert_eq!(read(&mut *stream, 64).unwrap(), b"", "closed");
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_conversation_goes_as_it_was_scripted_and_is_kept() {
    let dialer = ScriptedDialer::default().opening(
        &submission(),
        ScriptedStream::default()
            .answers("220 mail.example\r\n")
            .expects("STARTTLS\r\n")
            .answers("220 go ahead\r\n")
            .upgrades()
            .expects("AUTH PLAIN hunter2\r\n")
            .answers("235 ok\r\n")
            .closes(),
    );
    let mut stream = finished(dialer.dial(submission())).unwrap();
    assert!(!stream.secured());
    assert_eq!(read(&mut *stream, 64).unwrap(), b"220 mail.example\r\n");
    finished(stream.write("STARTTLS\r\n".into())).unwrap();
    assert_eq!(
        read(&mut *stream, 6).unwrap(),
        b"220 go",
        "a short buffer reads a part"
    );
    assert_eq!(
        read(&mut *stream, 0).unwrap(),
        b"",
        "an empty one reads nothing"
    );
    assert_eq!(read(&mut *stream, 64).unwrap(), b" ahead\r\n");
    finished(stream.start_tls()).unwrap();
    assert!(stream.secured());
    finished(stream.write(login())).unwrap();
    assert_eq!(read(&mut *stream, 64).unwrap(), b"235 ok\r\n");
    assert_eq!(read(&mut *stream, 64).unwrap(), b"", "closed");
    assert_eq!(read(&mut *stream, 64).unwrap(), b"", "and closed still");
    finished(stream.close());
    assert_eq!(dialer.finish(), Ok(()));
    assert_eq!(
        dialer.transcript(),
        [
            "open mail.example:587 plain",
            "C: STARTTLS\r\n",
            "TLS",
            "C: AUTH PLAIN [REDACTED]\r\n",
            "CLOSE"
        ]
    );
    assert_eq!(dialer.dialed(), [submission()]);
    assert!(!format!("{dialer:?}").contains("hunter2"));
    assert!(!format!("{:?}", ScriptedStream::default().expects("hunter2")).contains("hunter2"));
    // A dialer shows what it kept, as its transcript redacts it.
    assert_eq!(
        format!("{dialer:?}"),
        format!(
            "ScriptedDialer {{ transcript: {:?}, .. }}",
            dialer.transcript()
        )
    );
    // A stream shows its place and whether it is secured, and nothing it holds.
    assert_eq!(
        format!("{:?}", ScriptedStream::default().expects("hunter2")),
        format!(
            "ScriptedStream {{ place: {:?}, secured: false, .. }}",
            SecretText::plain("a scripted stream")
        )
    );
}

#[test]
fn what_strays_from_the_script_fails_and_is_named() {
    let dialer = ScriptedDialer::default()
        .opening(
            &submission(),
            ScriptedStream::default().expects("EHLO me\r\n").upgrades(),
        )
        .unreached(&Dial::tls("mail.example", 465).unwrap());
    let mut stream = finished(dialer.dial(submission())).unwrap();
    let read = read(&mut *stream, 8).unwrap_err();
    assert_eq!(read.unanswered(), UnansweredKind::Broken);
    let wrong = finished(stream.write(login())).unwrap_err();
    assert_eq!(wrong.reason(), "the test scripted something else");
    let other = finished(dialer.dial(Dial::plain("mail.example", 25).unwrap())).err();
    assert_eq!(
        other.map(|error| error.unanswered()),
        Some(UnansweredKind::Refused)
    );
    assert_eq!(
        dialer.finish().unwrap_err().to_string(),
        "what was asked is not what was scripted\n\
         - asked, and not scripted: a read, where the script has a write of EHLO me\n\
         - asked, and not scripted: a write of C: AUTH PLAIN [REDACTED], where the script has a write of EHLO me\n\
         - asked, and not scripted: open mail.example:25 plain\n\
         - scripted, and not asked: open mail.example:465 tls\n\
         - scripted, and not asked: a write of EHLO me\n\
         - scripted, and not asked: TLS"
    );
}

#[test]
fn tls_where_the_script_has_silence_or_a_break_strays_and_names_the_place_dialed() {
    let other = Dial::plain("mail.example", 25).unwrap();
    let dialer = ScriptedDialer::default()
        .opening(&submission(), ScriptedStream::default().silent())
        .opening(
            &other,
            ScriptedStream::default().breaks(UnansweredKind::Broken),
        );
    let mut silent = finished(dialer.dial(submission())).unwrap();
    let strayed = finished(silent.start_tls()).unwrap_err();
    assert_eq!(
        strayed.to_string(),
        "mail.example:587 broke off: the test scripted something else"
    );
    let mut broken = finished(dialer.dial(other)).unwrap();
    let strayed = finished(broken.start_tls()).unwrap_err();
    assert!(
        strayed.to_string().starts_with("mail.example:25 "),
        "{strayed}"
    );
    assert_eq!(
        dialer.finish().unwrap_err().to_string(),
        "what was asked is not what was scripted\n\
         - asked, and not scripted: TLS, where the script has silence\n\
         - asked, and not scripted: TLS, where the script has a connection that is broken\n\
         - scripted, and not asked: silence\n\
         - scripted, and not asked: a connection that is broken"
    );
}

#[test]
fn tls_is_refused_while_bytes_wait_unread_and_once_it_is_on() {
    let dialer = ScriptedDialer::default().opening(
        &submission(),
        ScriptedStream::default()
            .ahead("250 injected\r\n")
            .upgrades(),
    );
    let mut stream = finished(dialer.dial(submission())).unwrap();
    let refused = finished(stream.start_tls()).unwrap_err();
    assert_eq!(refused.unanswered(), UnansweredKind::Broken);
    assert_eq!(refused.reason(), "more was received before TLS began");
    assert_eq!(read(&mut *stream, 64).unwrap(), b"250 injected\r\n");
    finished(stream.start_tls()).unwrap();
    let again = finished(stream.start_tls()).unwrap_err();
    assert_eq!(again.reason(), "it is secured already");
    assert_eq!(dialer.finish(), Ok(()));
}

#[test]
fn a_late_answer_lost_to_a_deadline_is_read_by_the_next_read() {
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let tls = Dial::tls("mail.example", 465).unwrap();
    let dialer = ScriptedDialer::default().opening(
        &tls,
        ScriptedStream::default()
            .answers_at("220 late\r\n", Duration::from_secs(30), &timer)
            .silent(),
    );
    let mut stream = finished(dialer.dial(tls)).unwrap();
    assert!(stream.secured(), "TLS from its first byte");
    let mut buffer = [0; 16];
    {
        let mut read = pin!(stream.read(&mut buffer));
        assert_eq!(poll_once(read.as_mut()), Poll::Pending);
        clock.advance(Duration::from_secs(10));
        assert_eq!(poll_once(read.as_mut()), Poll::Pending);
    }
    clock.advance(Duration::from_secs(20));
    let answered = finished(stream.read(&mut buffer)).unwrap();
    assert_eq!(&buffer[..answered], b"220 late\r\n");
    let deadline = timer.sleep(Duration::from_secs(300));
    let raced = finished(timer.run(crate::testing::first(stream.read(&mut buffer), deadline)));
    assert_eq!(raced, None, "a silence lasts past any deadline");
    finished(stream.close());
    assert_eq!(dialer.finish(), Ok(()), "a silence read into is the end");
}

#[test]
fn a_place_can_fail_be_unreached_or_never_answer() {
    let silent = Dial::plain("slow.example", 25).unwrap();
    let mut held = submission();
    held.addresses = Some(Vec::new());
    let dialer = ScriptedDialer::default()
        .failing(&submission(), UnansweredKind::TimedOut)
        .silent(&silent);
    let failed = finished(dialer.dial(submission())).err().unwrap();
    assert_eq!(failed.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(failed.place(), "mail.example:587");
    let refused = finished(dialer.dial(held)).err().unwrap();
    assert_eq!(refused.reason(), "there is no address it may connect to");
    let mut never = pin!(dialer.dial(silent));
    for _ in 0..100 {
        assert!(poll_once(never.as_mut()).is_pending());
    }
    assert_eq!(dialer.finish(), Ok(()));
    let broken = ScriptedDialer::default().opening(
        &submission(),
        ScriptedStream::default()
            .breaks(UnansweredKind::Broken)
            .breaks(UnansweredKind::TimedOut),
    );
    let mut stream = finished(broken.dial(submission())).unwrap();
    assert_eq!(
        read(&mut *stream, 4).unwrap_err().unanswered(),
        UnansweredKind::Broken
    );
    let write = finished(stream.write("QUIT\r\n".into())).unwrap_err();
    assert_eq!(write.unanswered(), UnansweredKind::TimedOut);
    assert_eq!(broken.finish(), Ok(()));
}

#[test]
fn a_stream_alone_keeps_its_own_transcript() {
    let mut stream = ScriptedStream::default().expects("NOOP\r\n");
    finished(stream.write("NOOP\r\n".into())).unwrap();
    assert_eq!(stream.transcript(), ["C: NOOP\r\n"]);
    assert_eq!(stream.finish(), Ok(()));
    let unfinished = ScriptedStream::default().closes();
    assert!(
        unfinished.finish().is_err(),
        "a close never read into is left"
    );
    drop(stream.write("NOOP\r\n".into()));
    assert_eq!(
        stream.transcript().len(),
        1,
        "a write nobody waits for is not made"
    );
}

#[test]
fn an_answer_never_read_is_left_and_named_by_its_text() {
    let stream = ScriptedStream::default()
        .answers("220 mail.example\r\n")
        .ahead("250 ok\r\n");
    assert_eq!(
        stream.finish().unwrap_err().to_string(),
        "what was asked is not what was scripted\n\
         - scripted, and not asked: S: 220 mail.example\n\
         - scripted, and not asked: S: 250 ok"
    );
}

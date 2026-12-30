//! `lunarlight_mail::Replies` never stops the process, reads the same
//! replies however the bytes are cut, and holds every reply to its bounds;
//! a `Dialogue` handed the same bytes never stops the process either.
//!
//! `deliver`, carrying a dialogue that signs in over a connection that
//! answers with the same bytes, ends whatever it is sent, writes no
//! secret before the connection is secured, and says `QUIT` last wherever
//! it ends with an answer.
//!
//! The first byte says where the rest is cut in two, how the connection
//! opens, and whether it falls silent or closes once the bytes are read.

#![no_main]

use std::collections::VecDeque;
use std::future::pending;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use libfuzzer_sys::fuzz_target;
use lunarlight_http::HttpError;
use lunarlight_mail::{
    Address, Auth, Dialogue, Envelope, Error, MOST_REPLY, MOST_REPLY_LINES, Opening, Replies,
    Reply, Step, Waits, deliver,
};
use lunarlight_secret::{Secret, SecretText, Segment};
use lunarlight_socket::{Dial, Dialer, DynStream, Stream};
use lunarlight_testkit::{StoppedClock, StoppedTimer};

/// What a connection was asked to write, and whether a secret went out
/// before it was secured.
#[derive(Default)]
struct Written {
    lines: Vec<String>,
    leaked: bool,
}

/// A connection whose other side sends the fuzzer's pieces, one a read,
/// and then falls silent or closes; it takes every write.
struct Fuzzed {
    pieces: VecDeque<Vec<u8>>,
    silent: bool,
    secured: bool,
    written: Arc<Mutex<Written>>,
}

impl Stream for Fuzzed {
    async fn read(&mut self, buffer: &mut [u8]) -> Result<usize, HttpError> {
        let Some(piece) = self.pieces.front_mut() else {
            if self.silent {
                return pending().await;
            }
            return Ok(0);
        };
        let read = piece.len().min(buffer.len());
        buffer[..read].copy_from_slice(&piece[..read]);
        piece.drain(..read);
        if piece.is_empty() {
            self.pieces.pop_front();
        }
        Ok(read)
    }

    async fn write(&mut self, text: SecretText) -> Result<(), HttpError> {
        let secret = text
            .segments()
            .iter()
            .any(|segment| matches!(segment, Segment::Secret(_)));
        let mut written = self.written.lock().unwrap();
        written.leaked |= secret && !self.secured;
        written.lines.push(text.redacted());
        Ok(())
    }

    async fn start_tls(&mut self) -> Result<(), HttpError> {
        self.secured = true;
        Ok(())
    }

    fn secured(&self) -> bool {
        self.secured
    }

    async fn close(&mut self) {}
}

/// A dialer of one [`Fuzzed`] connection.
struct Once(Mutex<Option<Fuzzed>>);

impl Dialer for Once {
    async fn dial(&self, dial: Dial) -> Result<Box<dyn DynStream>, HttpError> {
        let mut stream = self.0.lock().unwrap().take().unwrap();
        stream.secured = dial.opens_secured();
        Ok(Box::new(stream))
    }
}

/// Every reply `pieces` hold, read as each arrives, and the error that
/// ended the reading, if one did.
fn read(pieces: &[&[u8]]) -> (Vec<Reply>, Option<&'static str>) {
    let mut replies = Replies::default();
    let mut read = Vec::new();
    for piece in pieces {
        replies.take(piece);
        loop {
            match replies.reply() {
                Ok(Some(reply)) => read.push(reply),
                Ok(None) => break,
                Err(error) => return (read, Some(Error::kind(&error))),
            }
        }
    }
    (read, None)
}

fuzz_target!(|data: &[u8]| {
    let Some((&cut, bytes)) = data.split_first() else {
        return;
    };
    let cut = usize::from(cut).min(bytes.len());
    let whole = read(&[bytes]);
    let (first, second) = bytes.split_at(cut);
    assert_eq!(read(&[first, second]), whole);
    for reply in &whole.0 {
        assert!((200..600).contains(&reply.code()));
        assert!(!reply.lines().is_empty() && reply.lines().len() <= MOST_REPLY_LINES);
        assert!(reply.lines().iter().map(String::len).sum::<usize>() <= MOST_REPLY);
        if let Some(enhanced) = reply.enhanced() {
            assert!(reply.lines()[0].starts_with(enhanced));
        }
        assert!(reply.named().starts_with(&reply.code().to_string()));
    }

    let mut dialogue = Dialogue::probing("client.example.org", Opening::StartTls).unwrap();
    for piece in [first, second] {
        match dialogue.receive(piece) {
            Ok(Step::StartTls) => {
                let _ = dialogue.secured();
            }
            Ok(Step::Quit(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }

    delivered(data[0], first, second);
});

/// A message delivered over a connection whose other side sends `first`
/// and `second`, opened and ended as `how` says.
fn delivered(how: u8, first: &[u8], second: &[u8]) {
    let opening = [Opening::Tls, Opening::StartTls, Opening::Plain][usize::from(how % 3)];
    let from = Address::parse("releases@example.org").unwrap();
    let envelope = Envelope::new(from, vec![Address::parse("ops@example.org").unwrap()]).unwrap();
    let auth = Auth::plain("sender", Secret::named("PASSWORD", "secret".to_owned())).unwrap();
    let message = "Subject: hi\r\n\r\nbody\r\n";
    let dialogue = Dialogue::sending("client.example.org", opening, envelope, message)
        .unwrap()
        .signing_in(auth);
    let written = Arc::new(Mutex::new(Written::default()));
    let dialer = Once(Mutex::new(Some(Fuzzed {
        pieces: [first.to_vec(), second.to_vec()].into(),
        silent: how & 0x80 != 0,
        secured: false,
        written: Arc::clone(&written),
    })));
    let clock = StoppedClock::default();
    let timer = StoppedTimer::new(&clock);
    let waits = Waits::new().at_most(Duration::from_secs(60));
    let work = deliver(
        &dialer,
        "smtp.example.org",
        opening.port(),
        dialogue,
        waits,
        &clock,
        &timer,
    );
    // Every read is raced against a wait, so nothing waits for ever.
    let outcome = timer.ran(work).expect("a delivery ends");
    let written = written.lock().unwrap();
    assert!(!written.leaked);
    if outcome.is_ok() {
        assert_eq!(written.lines.last().map(String::as_str), Some("QUIT\r\n"));
    }
}

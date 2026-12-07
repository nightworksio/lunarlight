//! `lunarlight_mail::Replies` never stops the process, reads the same
//! replies however the bytes are cut, and holds every reply to its bounds;
//! a `Dialogue` handed the same bytes never stops the process either.
//!
//! The first byte says where the rest is cut in two.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_mail::{
    Dialogue, Error, MOST_REPLY, MOST_REPLY_LINES, Opening, Replies, Reply, Step,
};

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
});

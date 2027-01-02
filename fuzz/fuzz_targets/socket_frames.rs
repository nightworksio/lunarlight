//! `lunarlight_socket::frame::Frames` reads any bytes a server sends without
//! stopping the process, gives the same answer however the bytes are cut,
//! holds no message past its bound and reads nothing after a close or a
//! fault; and a frame `frame` writes, its mask taken off as a server takes
//! it, reads back as what was written.
//!
//! The bytes, the places they are cut, the bound and the frames written are
//! all the fuzzer's. The bound is small, so it is reached.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_socket::frame::{
    Arrived, FrameError, Frames, MOST_CONTROL_BYTES, Opcode, closing, frame,
};

#[derive(Debug, Arbitrary)]
struct Input {
    stream: Vec<u8>,
    cuts: Vec<u16>,
    most: u16,
    written: Vec<Written>,
}

#[derive(Debug, Arbitrary)]
enum Written {
    Text(String, [u8; 4]),
    Binary(Vec<u8>, [u8; 4]),
    Ping(Vec<u8>, [u8; 4]),
    Pong(Vec<u8>, [u8; 4]),
    Close(u16, [u8; 4]),
}

/// What `chunks` read as, one after another, and whether more bytes after
/// them read as anything.
fn fed(most: usize, chunks: &[&[u8]]) -> Vec<Result<Arrived, FrameError>> {
    let mut frames = Frames::new(most);
    let mut arrived = Vec::new();
    let mut ended = false;
    for chunk in chunks {
        let mut rest = *chunk;
        while !rest.is_empty() {
            let space = frames.space();
            assert!(!space.is_empty(), "every byte waiting was framed");
            let count = space.len().min(rest.len());
            space
                .get_mut(..count)
                .unwrap()
                .copy_from_slice(rest.get(..count).unwrap());
            frames.filled(count);
            rest = rest.get(count..).unwrap();
            while let Some(next) = frames.arrived() {
                assert!(!ended, "something was read after a close or a fault");
                match &next {
                    Ok(Arrived::Text(text)) => assert!(text.len() <= most),
                    Ok(Arrived::Binary(bytes)) => assert!(bytes.len() <= most),
                    Ok(Arrived::Ping(bytes)) => assert!(bytes.len() <= MOST_CONTROL_BYTES),
                    Ok(Arrived::Close(_)) | Err(_) => ended = true,
                    Ok(_) => {}
                }
                arrived.push(next);
            }
        }
    }
    arrived
}

/// `framed` as a server would read it: its mask bit cleared, its key taken
/// out and its payload unmasked.
fn unmasked(framed: &[u8]) -> Vec<u8> {
    let at = match framed.get(1).map(|second| second & 0x7F) {
        Some(126) => 4,
        Some(127) => 10,
        _ => 2,
    };
    let key: [u8; 4] = framed.get(at..at + 4).unwrap().try_into().unwrap();
    let mut read = framed.get(..at).unwrap().to_vec();
    *read.get_mut(1).unwrap() &= 0x7F;
    let payload = framed.get(at + 4..).unwrap();
    read.extend(
        payload
            .iter()
            .zip(key.iter().cycle())
            .map(|(byte, mask)| byte ^ mask),
    );
    read
}

fuzz_target!(|input: Input| {
    let most = usize::from(input.most);
    let whole = fed(most, &[&input.stream]);
    let mut chunks = Vec::new();
    let mut rest = input.stream.as_slice();
    for cut in input.cuts {
        let (chunk, after) = rest.split_at(usize::from(cut).min(rest.len()));
        chunks.push(chunk);
        rest = after;
    }
    chunks.push(rest);
    assert_eq!(
        whole,
        fed(most, &chunks),
        "cut elsewhere, it read otherwise"
    );

    for written in input.written {
        let (framed, expected) = match written {
            Written::Text(text, key) => (
                frame(Opcode::Text, text.as_bytes(), key),
                Arrived::Text(text),
            ),
            Written::Binary(bytes, key) => {
                (frame(Opcode::Binary, &bytes, key), Arrived::Binary(bytes))
            }
            Written::Ping(bytes, key) => (
                frame(Opcode::Ping, &bytes, key),
                Arrived::Ping(bytes.into()),
            ),
            Written::Pong(bytes, key) => (frame(Opcode::Pong, &bytes, key), Arrived::Pong),
            Written::Close(code, key) => {
                let payload = closing(code);
                let said = (!payload.is_empty()).then_some(code);
                (frame(Opcode::Close, &payload, key), Arrived::Close(said))
            }
        };
        let Some(framed) = framed else {
            // Only a control frame is refused, and only for its length.
            assert!(!matches!(expected, Arrived::Text(_) | Arrived::Binary(_)));
            continue;
        };
        let read = fed(usize::MAX, &[&unmasked(&framed)]);
        assert_eq!(read, [Ok(expected)], "a frame written reads back as itself");
    }
});

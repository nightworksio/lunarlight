use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use lunarlight_said::Says as _;

use super::*;

/// How long reading a test's bytes may take. It takes milliseconds: frames
/// that stop moving forward fail the test here rather than hold its thread.
const IN_TIME: Duration = Duration::from_secs(10);

/// What `bytes` read as, handed over `chunk` bytes at a time, until the
/// frames answer nothing with every byte handed over.
fn read_in(bytes: &[u8], most: usize, chunk: usize) -> Vec<Result<Arrived, FrameError>> {
    let bytes = bytes.to_vec();
    let (answer, answered) = mpsc::channel();
    let reading = move || {
        let mut frames = Frames::new(most);
        let mut arrived = Vec::new();
        let mut rest = bytes.as_slice();
        loop {
            while let Some(next) = frames.arrived() {
                arrived.push(next);
            }
            if rest.is_empty() {
                return answer.send(arrived);
            }
            let space = frames.space();
            let count = chunk.min(space.len()).min(rest.len());
            assert_ne!(count, 0, "no space is left once all that arrived is taken");
            space[..count].copy_from_slice(&rest[..count]);
            frames.filled(count);
            rest = &rest[count..];
        }
    };
    thread::Builder::new().spawn(reading).unwrap();
    answered
        .recv_timeout(IN_TIME)
        .expect("the bytes are read to their end in time")
}

/// What `bytes` read as, whole and a byte at a time alike.
fn read(bytes: &[u8], most: usize) -> Vec<Result<Arrived, FrameError>> {
    let whole = read_in(bytes, most, usize::MAX);
    assert_eq!(
        whole,
        read_in(bytes, most, 1),
        "cut anywhere, it reads the same"
    );
    whole
}

/// A frame a server sends, unmasked, its length written in as few bytes as
/// hold it.
fn served(first: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![first];
    match payload.len() {
        short @ 0..=125 => frame.push(u8::try_from(short).unwrap()),
        medium @ 126..=0xFFFF => {
            frame.push(126);
            frame.extend(u16::try_from(medium).unwrap().to_be_bytes());
        }
        long => {
            frame.push(127);
            frame.extend(u64::try_from(long).unwrap().to_be_bytes());
        }
    }
    frame.extend(payload);
    frame
}

fn protocol(why: Broken) -> Result<Arrived, FrameError> {
    let fault = FrameError::Protocol { why };
    Err(fault)
}

fn text(text: &str) -> Arrived {
    Arrived::Text(text.to_owned())
}

const MOST: usize = 1 << 20;

#[test]
fn the_rfc_s_own_examples_read_as_it_says() {
    // RFC 6455 §5.7.
    let hello = [0x81, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f];
    assert_eq!(read(&hello, MOST), [Ok(text("Hello"))]);
    let fragmented = [0x01, 0x03, 0x48, 0x65, 0x6c, 0x80, 0x02, 0x6c, 0x6f];
    assert_eq!(read(&fragmented, MOST), [Ok(text("Hello"))]);
    let ping = [0x89, 0x05, 0x48, 0x65, 0x6c, 0x6c, 0x6f];
    assert_eq!(
        read(&ping, MOST),
        [Ok(Arrived::Ping(Zeroizing::new(b"Hello".to_vec())))]
    );
    let mut medium = vec![0x82, 0x7E, 0x01, 0x00];
    medium.extend([7; 256]);
    assert_eq!(read(&medium, MOST), [Ok(Arrived::Binary(vec![7; 256]))]);
    let mut long = vec![0x82, 0x7F, 0, 0, 0, 0, 0, 1, 0, 0];
    long.extend(vec![9; 65536]);
    assert_eq!(
        read_in(&long, MOST, 4096),
        [Ok(Arrived::Binary(vec![9; 65536]))]
    );
}

#[test]
fn a_frame_written_is_masked_with_its_key_as_the_rfc_shows() {
    let key = [0x37, 0xfa, 0x21, 0x3d];
    let framed = frame(Opcode::Text, b"Hello", key).unwrap();
    assert_eq!(
        *framed,
        [
            0x81, 0x85, 0x37, 0xfa, 0x21, 0x3d, 0x7f, 0x9f, 0x4d, 0x51, 0x58
        ]
    );
    let pong = frame(Opcode::Pong, b"", key).unwrap();
    assert_eq!(*pong, [0x8A, 0x80, 0x37, 0xfa, 0x21, 0x3d]);
    for (opcode, first) in [
        (Opcode::Binary, 0x82),
        (Opcode::Close, 0x88),
        (Opcode::Ping, 0x89),
    ] {
        assert_eq!(frame(opcode, b"", key).unwrap()[0], first, "{opcode:?}");
    }
}

#[test]
fn a_frame_written_takes_its_length_in_as_few_bytes_as_hold_it() {
    let key = [1, 2, 3, 4];
    for (length, head) in [
        (125, vec![0x82, 0xFD]),
        (126, vec![0x82, 0xFE, 0, 126]),
        (65535, vec![0x82, 0xFE, 0xFF, 0xFF]),
        (65536, vec![0x82, 0xFF, 0, 0, 0, 0, 0, 1, 0, 0]),
    ] {
        let payload = vec![0; length];
        let framed = frame(Opcode::Binary, &payload, key).unwrap();
        assert_eq!(framed[..head.len()], head, "{length}");
        assert_eq!(&framed[head.len()..head.len() + 4], key);
        assert_eq!(framed.len(), head.len() + 4 + length);
        let unmasked: Vec<u8> = framed[head.len() + 4..]
            .iter()
            .zip(key.iter().cycle())
            .map(|(byte, mask)| byte ^ mask)
            .collect();
        assert_eq!(unmasked, payload);
    }
}

#[test]
fn a_control_frame_longer_than_125_bytes_is_never_written() {
    let key = [0; 4];
    for opcode in [Opcode::Close, Opcode::Ping, Opcode::Pong] {
        assert!(frame(opcode, &[0; 125], key).is_some(), "{opcode:?}");
        assert!(frame(opcode, &[0; 126], key).is_none(), "{opcode:?}");
    }
    assert!(frame(Opcode::Text, &[b'a'; 126], key).is_some());
}

#[test]
fn a_close_says_its_code_where_it_is_one_a_close_carries() {
    for code in [1000, 1001, 1002, 1003, 1007, 1011, 1014, 3000, 4000, 4999] {
        assert!(sendable(code), "{code}");
        assert_eq!(closing(code), code.to_be_bytes().to_vec());
    }
    for code in [0, 999, 1004, 1005, 1006, 1015, 1016, 2999, 5000, u16::MAX] {
        assert!(!sendable(code), "{code}");
        assert_eq!(closing(code), Vec::<u8>::new(), "{code}");
    }
}

#[test]
fn a_close_is_read_with_its_code_and_ends_the_socket() {
    let mut bytes = served(0x88, &[0x0F, 0xA0, b'b', b'y', b'e']);
    bytes.extend(served(0x81, b"after"));
    assert_eq!(read(&bytes, MOST), [Ok(Arrived::Close(Some(4000)))]);
    assert_eq!(read(&served(0x88, &[]), MOST), [Ok(Arrived::Close(None))]);
}

#[test]
fn a_close_that_cannot_be_read_is_a_fault() {
    for (payload, fault) in [
        (vec![0x03], protocol(Broken::CutCode)),
        (vec![0x03, 0xED], protocol(Broken::UnsentCode)),
        (vec![0x03, 0xE7], protocol(Broken::UnsentCode)),
        (vec![0x03, 0xE8, 0xFF], Err(FrameError::NotText)),
    ] {
        assert_eq!(read(&served(0x88, &payload), MOST), [fault], "{payload:?}");
    }
}

#[test]
fn a_frame_a_client_may_not_take_is_a_fault_as_soon_as_it_is_seen() {
    for (bytes, why) in [
        (vec![0xC1, 0x00], Broken::Extended),
        (vec![0xA1, 0x00], Broken::Extended),
        (vec![0x91, 0x00], Broken::Extended),
        (vec![0x81, 0x81], Broken::Masked),
        (vec![0x83, 0x00], Broken::Opcode),
        (vec![0x8B, 0x00], Broken::Opcode),
        (vec![0x09, 0x00], Broken::Fragmented),
        (vec![0x89, 0x7E], Broken::LongControl),
        (vec![0x80, 0x00], Broken::Unbegun),
        (vec![0x01, 0x01, b'a', 0x81, 0x00], Broken::Unfinished),
        (vec![0x01, 0x01, b'a', 0x02, 0x00], Broken::Unfinished),
    ] {
        assert_eq!(read(&bytes, MOST), [protocol(why)], "{bytes:x?}");
    }
}

#[test]
fn a_control_frame_of_125_bytes_and_a_message_of_126_are_taken() {
    let ping = served(0x89, &[b'p'; MOST_CONTROL_BYTES]);
    assert_eq!(
        read(&ping, MOST),
        [Ok(Arrived::Ping(Zeroizing::new(vec![
            b'p';
            MOST_CONTROL_BYTES
        ])))]
    );
    // The shortest length written in two bytes.
    let medium = served(0x82, &[7; 126]);
    assert_eq!(medium[1], 126);
    assert_eq!(read(&medium, MOST), [Ok(Arrived::Binary(vec![7; 126]))]);
}

#[test]
fn a_head_is_read_a_byte_a_turn_and_a_payload_waits_for_its_bytes() {
    let mut frames = Frames::new(MOST);
    let head = [0x81, 0x05];
    frames.space()[..head.len()].copy_from_slice(&head);
    frames.filled(head.len());
    for heard in 1..=2 {
        assert!(matches!(frames.step(), Ok(Step::Read)));
        assert_eq!((frames.heard, frames.start), (heard, heard));
    }
    assert!(matches!(frames.step(), Ok(Step::Read)));
    assert!(frames.frame.as_ref().is_some_and(|frame| frame.left == 5));
    // None of the payload has come: one turn asks for more, and takes
    // nothing.
    assert!(matches!(frames.step(), Ok(Step::More)));
    assert!(frames.frame.as_ref().is_some_and(|frame| frame.left == 5));
}

#[test]
fn a_message_grows_its_buffer_by_doubling_and_only_when_it_is_full() {
    let mut message = Zeroizing::new(Vec::new());
    held(&mut message, b"0123456789", MOST);
    assert_eq!(message.capacity(), 256);
    let buffer = message.as_ptr();
    held(&mut message, &[0; 246], MOST);
    assert_eq!(message.len(), 256);
    assert_eq!(message.as_ptr(), buffer, "a full buffer is kept");
    held(&mut message, b"x", MOST);
    assert_eq!(message.capacity(), 512);
    // Never past what a message may hold, unless the bytes need it.
    let mut short = Zeroizing::new(Vec::new());
    held(&mut short, b"abc", 16);
    assert_eq!(short.capacity(), 16);
}

#[test]
fn a_length_is_written_in_as_few_bytes_as_hold_it_and_fits_63_bits() {
    let longer = Broken::LongLength;
    for (bytes, fault) in [
        (vec![0x82, 126, 0, 125], protocol(longer)),
        (
            vec![0x82, 127, 0, 0, 0, 0, 0, 0, 0xFF, 0xFF],
            protocol(longer),
        ),
        (
            vec![0x82, 127, 0x80, 0, 0, 0, 0, 0, 0, 0],
            protocol(Broken::HighBit),
        ),
    ] {
        assert_eq!(read(&bytes, MOST), [fault], "{bytes:x?}");
    }
}

#[test]
fn a_message_longer_than_taken_is_refused_by_its_head_before_its_bytes() {
    // The head alone says 2^40 bytes follow: none need come.
    let head = [0x82, 127, 0, 0, 1, 0, 0, 0, 0, 0];
    assert_eq!(read(&head, MOST), [Err(FrameError::TooLong)]);
    assert_eq!(
        read(&served(0x81, &[b'x'; 17]), 16),
        [Err(FrameError::TooLong)]
    );
    assert_eq!(
        read(&served(0x81, &[b'x'; 16]), 16),
        [Ok(text(&"x".repeat(16)))]
    );
    // Its fragments count together.
    let mut fragments = served(0x01, &[b'x'; 10]);
    fragments.extend(served(0x80, &[b'x'; 7]));
    assert_eq!(read(&fragments, 16), [Err(FrameError::TooLong)]);
    // A control frame is not a message, and counts for none.
    let mut between = served(0x01, &[b'x'; 10]);
    between.extend(served(0x89, &[b'p'; 20]));
    between.extend(served(0x80, &[b'x'; 6]));
    assert_eq!(
        read(&between, 16),
        [
            Ok(Arrived::Ping(Zeroizing::new(vec![b'p'; 20]))),
            Ok(text(&"x".repeat(16)))
        ]
    );
}

#[test]
fn text_is_utf8_however_its_fragments_cut_its_characters() {
    let mut cut = served(0x01, &[b'c', b'a', b'f', 0xC3]);
    cut.extend(served(0x00, &[0xA9]));
    cut.extend(served(0x80, b"!"));
    assert_eq!(read(&cut, MOST), [Ok(text("café!"))]);
    let mut short = served(0x01, b"caf");
    short.extend(served(0x80, &[0xC3]));
    assert_eq!(read(&short, MOST), [Err(FrameError::NotText)]);
    assert_eq!(
        read(&served(0x81, &[0xC3]), MOST),
        [Err(FrameError::NotText)]
    );
    // A byte that begins no character fails with the fragment it is in,
    // before the message ends.
    let early = served(0x01, &[b'a', 0xFF]);
    assert_eq!(read(&early, MOST), [Err(FrameError::NotText)]);
    // Binary is bytes, whatever they are.
    assert_eq!(
        read(&served(0x82, &[0xFF]), MOST),
        [Ok(Arrived::Binary(vec![0xFF]))]
    );
}

#[test]
fn control_frames_come_between_a_message_s_fragments() {
    let mut bytes = served(0x02, &[1]);
    bytes.extend(served(0x8A, b"p"));
    bytes.extend(served(0x00, &[2]));
    bytes.extend(served(0x89, b""));
    bytes.extend(served(0x80, &[3]));
    bytes.extend(served(0x81, b""));
    assert_eq!(
        read(&bytes, MOST),
        [
            Ok(Arrived::Pong),
            Ok(Arrived::Ping(Zeroizing::new(Vec::new()))),
            Ok(Arrived::Binary(vec![1, 2, 3])),
            Ok(text("")),
        ]
    );
}

#[test]
fn nothing_is_read_after_a_fault() {
    let mut bytes = vec![0x83, 0x00];
    bytes.extend(served(0x81, b"after"));
    let mut frames = Frames::new(MOST);
    let space = frames.space();
    space[..bytes.len()].copy_from_slice(&bytes);
    frames.filled(bytes.len());
    assert!(matches!(
        frames.arrived(),
        Some(Err(FrameError::Protocol { .. }))
    ));
    assert_eq!(frames.arrived(), None);
    // What comes after is dropped, so there is always room for it.
    for _ in 0..3 {
        let space = frames.space();
        let all = space.len();
        assert!(all >= 16 << 10);
        space.fill(0x81);
        frames.filled(all);
        assert_eq!(frames.arrived(), None);
    }
}

#[test]
fn bytes_received_past_what_arrived_wait_for_the_next_and_none_are_lost() {
    let mut frames = Frames::new(MOST);
    let mut bytes = served(0x81, b"one");
    bytes.extend(served(0x81, b"two"));
    bytes.extend(&served(0x81, b"three")[..3]);
    frames.space()[..bytes.len()].copy_from_slice(&bytes);
    frames.filled(bytes.len());
    assert_eq!(frames.arrived(), Some(Ok(text("one"))));
    // Space asked for between them keeps what waits, and is all the rest.
    let waiting = bytes.len() - served(0x81, b"one").len();
    let room = frames.space().len();
    assert_eq!(room, INBOX - waiting);
    assert_eq!(frames.arrived(), Some(Ok(text("two"))));
    assert_eq!(frames.arrived(), None);
    assert!(frames.space().len() >= room);
    let rest = &served(0x81, b"three")[3..];
    frames.space()[..rest.len()].copy_from_slice(rest);
    frames.filled(rest.len());
    assert_eq!(frames.arrived(), Some(Ok(text("three"))));
}

#[test]
fn space_is_never_claimed_past_its_end() {
    let mut frames = Frames::new(MOST);
    let all = frames.space().len();
    frames.filled(all + 10);
    assert_eq!(frames.space().len(), 0);
    // Zeros are a continuation of nothing.
    assert!(matches!(
        frames.arrived(),
        Some(Err(FrameError::Protocol { .. }))
    ));
}

#[test]
fn what_arrived_and_what_is_held_are_shown_by_length_alone() {
    let shown = [
        (Arrived::Text("tok-4f9a".to_owned()), "Text(8 bytes)"),
        (Arrived::Binary(vec![1, 2]), "Binary(2 bytes)"),
        (Arrived::Ping(Zeroizing::new(vec![1])), "Ping(1 byte)"),
        (Arrived::Ping(Zeroizing::new(vec![1, 2])), "Ping(2 bytes)"),
        (Arrived::Text("a".to_owned()), "Text(1 byte)"),
        (Arrived::Binary(vec![1]), "Binary(1 byte)"),
        (Arrived::Pong, "Pong"),
        (Arrived::Close(Some(1000)), "Close(1000)"),
        (Arrived::Close(None), "Close"),
    ];
    for (arrived, said) in shown {
        assert_eq!(format!("{arrived:?}"), said);
    }
    let mut frames = Frames::new(16);
    let bytes = served(0x01, b"tok-4f9a");
    frames.space()[..bytes.len()].copy_from_slice(&bytes);
    frames.filled(bytes.len());
    assert_eq!(frames.arrived(), None);
    assert_eq!(
        format!("{frames:?}"),
        "Frames { waiting: 0, message: 8, most: 16, over: false, from_client: false, .. }"
    );
}

#[test]
fn each_fault_says_its_code_its_kind_and_why() {
    for (fault, code, kind, said) in [
        (
            FrameError::Protocol {
                why: Broken::Masked,
            },
            1002,
            "protocol",
            "the other side broke the WebSocket protocol: a frame from the server is masked",
        ),
        (
            FrameError::NotText,
            1007,
            "not_text",
            "the other side sent text that is not UTF-8",
        ),
        (
            FrameError::TooLong,
            1009,
            "too_long",
            "the other side sent a message longer than is taken",
        ),
    ] {
        assert_eq!(fault.code(), code);
        assert_eq!(fault.kind(), kind);
        assert_eq!(fault.to_string(), said);
    }
}

#[test]
fn what_was_received_is_wiped_as_soon_as_all_of_it_is_read() {
    let mut frames = Frames::new(64);
    let frame = served(0x81, b"hunter2");
    frames.space()[..frame.len()].copy_from_slice(&frame);
    frames.filled(frame.len());
    assert_eq!(frames.arrived(), Some(Ok(text("hunter2"))));
    assert_eq!(frames.arrived(), None);
    assert!(
        frames.inbox.iter().all(|byte| *byte == 0),
        "what was read waits for the next read to be wiped"
    );
    assert_eq!((frames.start, frames.end), (0, 0));
}

/// What `bytes`, sent by a client, read as, whole and a byte at a time
/// alike, as a server reads them.
fn heard(bytes: &[u8], most: usize) -> Vec<Result<Arrived, FrameError>> {
    let read_in = |chunk: usize| {
        let mut frames = Frames::from_client(most);
        let mut arrived = Vec::new();
        let mut rest = bytes;
        loop {
            while let Some(next) = frames.arrived() {
                arrived.push(next);
            }
            if rest.is_empty() {
                return arrived;
            }
            let space = frames.space();
            let count = chunk.min(space.len()).min(rest.len());
            assert_ne!(count, 0, "no space is left once all that arrived is taken");
            space[..count].copy_from_slice(&rest[..count]);
            frames.filled(count);
            rest = &rest[count..];
        }
    };
    let whole = read_in(usize::MAX);
    assert_eq!(whole, read_in(1), "cut anywhere, it reads the same");
    whole
}

/// The key the tests' clients mask with, which RFC 6455's own example uses.
const KEY: [u8; 4] = [0x37, 0xFA, 0x21, 0x3D];

#[test]
fn a_server_reads_what_a_client_masked_as_rfc_6455_writes_it() {
    // RFC 6455 §5.7: a masked text frame of "Hello".
    let hello = [
        0x81, 0x85, 0x37, 0xFA, 0x21, 0x3D, 0x7F, 0x9F, 0x4D, 0x51, 0x58,
    ];
    assert_eq!(heard(&hello, MOST), [Ok(text("Hello"))]);
    assert_eq!(&*frame(Opcode::Text, b"Hello", KEY).unwrap(), &hello);
}

#[test]
fn a_server_reads_every_length_and_fragment_a_client_masked() {
    for length in [0, 1, 125, 126, 0xFFFF, 0x1_0000] {
        let payload: Vec<u8> = (0..length).map(|at: usize| at.to_le_bytes()[0]).collect();
        let sent = frame(Opcode::Binary, &payload, KEY).unwrap();
        assert_eq!(
            heard(&sent, MOST),
            [Ok(Arrived::Binary(payload))],
            "{length}"
        );
    }
    let mut cut = frame(Opcode::Text, b"Hel", KEY).unwrap().to_vec();
    cut[0] &= !FIN;
    let mut rest = frame(Opcode::Text, b"lo", [1, 2, 3, 4]).unwrap().to_vec();
    rest[0] = FIN | CONTINUATION;
    let ping = frame(Opcode::Ping, b"there?", [9, 8, 7, 6]).unwrap();
    let bytes = [cut, ping.to_vec(), rest].concat();
    let pinged = Arrived::Ping(Zeroizing::new(b"there?".to_vec()));
    assert_eq!(heard(&bytes, MOST), [Ok(pinged), Ok(text("Hello"))]);
}

#[test]
fn a_server_refuses_a_frame_the_client_did_not_mask() {
    assert_eq!(
        heard(&served(0x81, b"hi"), MOST),
        [protocol(Broken::Unmasked)]
    );
}

#[test]
fn a_server_holds_a_client_to_the_same_rules_as_a_client_holds_a_server() {
    let long = frame(Opcode::Binary, &[0; 17], KEY).unwrap();
    assert_eq!(heard(&long, 16), [Err(FrameError::TooLong)]);
    let close = frame(Opcode::Close, &1005_u16.to_be_bytes(), KEY).unwrap();
    assert_eq!(heard(&close, MOST), [protocol(Broken::UnsentCode)]);
    let broken = frame(Opcode::Text, &[0xFF], KEY).unwrap();
    assert_eq!(heard(&broken, MOST), [Err(FrameError::NotText)]);
    let closed = frame(Opcode::Close, &closing(1001), KEY).unwrap();
    assert_eq!(heard(&closed, MOST), [Ok(Arrived::Close(Some(1001)))]);
}

#[test]
fn a_client_reads_what_a_server_wrote_unmasked() {
    for length in [0, 125, 126, 0x1_0000] {
        let payload = vec![b'a'; length];
        let written = unmasked(Opcode::Binary, &payload).unwrap();
        assert_eq!(&*written, &served(0x82, &payload), "{length}");
        assert_eq!(read(&written, MOST), [Ok(Arrived::Binary(payload))]);
    }
    assert_eq!(unmasked(Opcode::Pong, &[0; MOST_CONTROL_BYTES + 1]), None);
    assert_eq!(
        &*unmasked(Opcode::Close, &closing(1000)).unwrap(),
        &[0x88, 0x02, 0x03, 0xE8]
    );
}

#[test]
fn each_broken_rule_has_a_kind_and_a_sentence_of_its_own() {
    for (broken, kind, said) in [
        (
            Broken::Extended,
            "extended",
            "a frame has a bit set that no extension agreed on",
        ),
        (
            Broken::Unmasked,
            "unmasked",
            "a frame from the client is not masked",
        ),
        (
            Broken::Masked,
            "masked",
            "a frame from the server is masked",
        ),
        (
            Broken::Unbegun,
            "unbegun",
            "a frame goes on with a message that was never begun",
        ),
        (
            Broken::Opcode,
            "opcode",
            "a frame's opcode is one kept for later",
        ),
        (
            Broken::Fragmented,
            "fragmented",
            "a control frame is cut into fragments",
        ),
        (
            Broken::LongControl,
            "long_control",
            "a control frame is longer than 125 bytes",
        ),
        (
            Broken::Unfinished,
            "unfinished",
            "a message is begun before the one going on has ended",
        ),
        (
            Broken::LongLength,
            "long_length",
            "a frame's length is written longer than it needs",
        ),
        (
            Broken::HighBit,
            "high_bit",
            "a frame's length has its highest bit set",
        ),
        (Broken::CutCode, "cut_code", "a close's code is cut short"),
        (
            Broken::UnsentCode,
            "unsent_code",
            "a close carries a code that is never sent",
        ),
    ] {
        assert_eq!(broken.kind(), kind);
        assert_eq!(broken.to_string(), said);
        assert_eq!(broken.said().id(), format!("socket.broken.{kind}"));
        assert_eq!(
            FrameError::Protocol { why: broken }.said().json(),
            format!(
                r#"{{"id":"socket.fault.protocol","arguments":{{"reason":{{"id":"socket.broken.{kind}","arguments":{{}}}}}}}}"#
            )
        );
    }
}

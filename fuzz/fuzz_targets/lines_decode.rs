//! `lunarlight_lines::Decoding` reads any bytes, with any of its choices,
//! without stopping the process, and answers each as it promises.
//!
//! The first byte of the input chooses: UTF-16 by its mark, UTF-16 told by
//! `<`, Windows-1252 for what is not UTF-8, the line ends a refusal counts,
//! and a bound of all the bytes or half of them. The rest are the bytes.
//!
//! A text it reads is the bytes in the encoding it names, its byte order
//! mark left out: UTF-8 is the bytes after the mark, UTF-16 written again in
//! its byte order is the bytes after the mark, and Windows-1252 is a
//! character of the table for each byte, read only where the bytes are not
//! UTF-8. Its lines were read from bytes that follow each other from the
//! mark to the end. A refusal is of the kind the bytes call for, at a byte
//! within them.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_lines::{
    DecodeError, DecodeKind, Decoded, Decoding, Encoding, Ends, split, windows_1252,
};

fuzz_target!(|data: &[u8]| {
    let Some((&choices, bytes)) = data.split_first() else {
        return;
    };
    let most = if choices & 0x80 != 0 {
        bytes.len() / 2
    } else {
        bytes.len()
    };
    let mut decoding = Decoding::new(most);
    if choices & 1 != 0 {
        decoding = decoding.utf16();
    }
    if choices & 2 != 0 {
        decoding = decoding.starting_with(b'<');
    }
    if choices & 4 != 0 {
        decoding = decoding.windows_1252();
    }
    let ends = if choices & 8 != 0 {
        Ends::Newline
    } else {
        Ends::All
    };
    decoding = decoding.ends(ends);
    match decoding.decode(bytes) {
        Ok(decoded) => read(bytes, choices, &decoded, ends),
        Err(error) => refused(bytes, choices, most, error),
    }
});

/// Every promise a text read from `bytes` keeps.
fn read(bytes: &[u8], choices: u8, decoded: &Decoded<'_>, ends: Ends) {
    let text = decoded.text();
    let utf16 = choices & 3 != 0;
    let mark = match (decoded.encoding(), decoded.marked()) {
        (Encoding::Utf8, true) => 3,
        (Encoding::Utf16Le | Encoding::Utf16Be, true) => 2,
        (_, false) => 0,
        (encoding, true) => panic!("{encoding} is never marked"),
    };
    let body = &bytes[mark..];
    match decoded.encoding() {
        Encoding::Utf8 => {
            assert_eq!(text.as_bytes(), body);
            assert_eq!(decoded.marked(), bytes.starts_with(b"\xEF\xBB\xBF"));
        }
        Encoding::Utf16Le | Encoding::Utf16Be => {
            assert!(utf16, "UTF-16 was not asked for");
            let low = decoded.encoding() == Encoding::Utf16Le;
            let written: Vec<u8> = text
                .encode_utf16()
                .flat_map(|unit| {
                    if low {
                        unit.to_le_bytes()
                    } else {
                        unit.to_be_bytes()
                    }
                })
                .collect();
            assert_eq!(written, body);
        }
        Encoding::Windows1252 => {
            assert!(choices & 4 != 0, "Windows-1252 was not asked for");
            let after = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
            assert!(
                std::str::from_utf8(after).is_err(),
                "UTF-8 read as Windows-1252"
            );
            let read: Vec<char> = text.chars().collect();
            let table: Vec<char> = bytes.iter().map(|byte| windows_1252(*byte)).collect();
            assert_eq!(read, table);
        }
        encoding => panic!("{encoding} is read from nothing asked for"),
    }
    assert_eq!(decoded.source_offset(text.len()), bytes.len());
    let mut next = mark;
    for line in split(text, ends) {
        assert_eq!(decoded.source_offset(line.whole.start), next);
        next += decoded.source_len(line.whole);
    }
    assert_eq!(next, bytes.len());
}

/// Every promise a refusal of `bytes` keeps.
fn refused(bytes: &[u8], choices: u8, most: usize, error: DecodeError) {
    if bytes.len() > most {
        assert_eq!(error.reason(), DecodeKind::TooLarge { most });
        assert_eq!((error.at(), error.line()), (None, None));
        return;
    }
    let at = error.at().expect("a fault within the bound has a place");
    assert!(at < bytes.len(), "{at} is past {} bytes", bytes.len());
    assert!(error.line().is_some_and(|line| line >= 1));
    match error.reason() {
        DecodeKind::NotUtf8 => {
            assert_eq!(choices & 4, 0, "Windows-1252 reads every byte");
            let mark = if bytes.starts_with(b"\xEF\xBB\xBF") {
                3
            } else {
                0
            };
            let fault = std::str::from_utf8(&bytes[mark..]).expect_err("not UTF-8");
            assert_eq!(at, mark + fault.valid_up_to());
        }
        DecodeKind::LoneSurrogate | DecodeKind::OddLength => {
            assert!(choices & 3 != 0, "UTF-16 was not asked for");
        }
        kind => panic!("{} is no refusal of bytes within the bound", kind.name()),
    }
}

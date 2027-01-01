//! `lunarlight_bytes` reads any bytes from the front, by any reads, without
//! stopping the process: a read that does not fit takes nothing, and what
//! the others took is the bytes in their order.
//!
//! Digits are read as a number within its bound or not at all, as an
//! arithmetic wider than the number's own reads them.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_bytes::{Reader, decimal, digits, leading_digits};

#[derive(Debug, Arbitrary)]
enum Read {
    Take(usize),
    Byte,
    U16,
    U32,
    U64,
    CountedByU8,
    CountedByU16,
}

#[derive(Debug, Arbitrary)]
struct Case {
    bytes: Vec<u8>,
    reads: Vec<Read>,
    text: String,
    most: u64,
}

fuzz_target!(|case: Case| {
    let mut reader = Reader::new(&case.bytes);
    for read in &case.reads {
        let before = reader.left();
        let taken = match read {
            Read::Take(length) => reader.take(*length).map(<[u8]>::len),
            Read::Byte => reader.byte().map(|_| 1),
            Read::U16 => reader.u16().map(|_| 2),
            Read::U32 => reader.u32().map(|_| 4),
            Read::U64 => reader.u64().map(|_| 8),
            Read::CountedByU8 => reader.counted_u8().map(|taken| taken.len() + 1),
            Read::CountedByU16 => reader.counted_u16().map(|taken| taken.len() + 2),
        };
        assert_eq!(reader.left(), &before[taken.unwrap_or(0)..]);
        assert_eq!(reader.end().is_ok(), reader.left().is_empty());
    }

    let text = case.text.as_str();
    let leading = leading_digits(text);
    assert_eq!(digits(text), leading > 0 && leading == text.len());
    let wide = digits(text)
        .then(|| text.trim_start_matches('0'))
        .filter(|written| written.len() <= 20)
        .map(|written| written.parse::<u128>().unwrap_or(0))
        .filter(|number| *number <= u128::from(case.most));
    assert_eq!(decimal(text, case.most).map(u128::from), wide);
});

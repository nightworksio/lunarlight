use super::*;

/// The tokens of a window nothing was found in before.
fn tokens(bytes: &[u8], from: usize) -> Vec<Token> {
    Places::new().tokens(bytes, from)
}

/// `bytes` as literals.
fn literals(bytes: &[u8]) -> Vec<Token> {
    bytes.iter().copied().map(Token::Literal).collect()
}

const fn same(length: u16, distance: u16) -> Token {
    Token::Match { length, distance }
}

#[test]
fn bytes_seen_before_are_a_match_and_others_literals() {
    assert_eq!(tokens(b"", 0), Vec::<Token>::new());
    assert_eq!(tokens(b"abab", 0), literals(b"abab"));
    let mut read = literals(b"abcX");
    read.extend([same(3, 4), Token::Literal(b'Y')]);
    assert_eq!(tokens(b"abcXabcY", 0), read);
    // A match runs on into what it makes.
    assert_eq!(tokens(b"aaaa", 0), [Token::Literal(b'a'), same(3, 1)]);
    // The bytes before the first are reached and not said again.
    assert_eq!(tokens(b"abcXabc", 4), [same(3, 4)]);
    assert_eq!(tokens(b"abc", 3), Vec::<Token>::new());
}

#[test]
fn a_match_is_the_longest_found_and_the_nearest_of_those() {
    assert_eq!(tokens(b"abcdef1abcd2abcdefg", 12)[0], same(6, 12));
    assert_eq!(tokens(b"abcd1abcd2abcd3", 10)[0], same(4, 5));
}

#[test]
fn a_match_is_of_258_bytes_at_most() {
    let zeros = [0; 600];
    assert_eq!(
        tokens(&zeros[..260], 0),
        [Token::Literal(0), same(258, 1), Token::Literal(0)]
    );
    assert_eq!(
        tokens(&zeros[..517], 0),
        [Token::Literal(0), same(258, 1), same(258, 1)]
    );
}

#[test]
fn a_match_reaches_back_as_far_as_deflate_reads_and_no_further() {
    let far = |between: usize| {
        let mut bytes = b"abc".to_vec();
        bytes.resize(between, 0);
        bytes.extend_from_slice(b"abc");
        tokens(&bytes, between)
    };
    assert_eq!(far(WINDOW), [same(3, 32_768)]);
    assert_eq!(far(WINDOW + 1), literals(b"abc"));
}

#[test]
fn as_many_places_are_tried_as_are_said() {
    let after = |others: u8| {
        let mut bytes = b"abcQRS".to_vec();
        for other in 0..others {
            bytes.extend_from_slice(&[b'a', b'b', b'c', 0x80 | other]);
        }
        let from = bytes.len();
        bytes.extend_from_slice(b"abcQRS");
        tokens(&bytes, from)[0]
    };
    assert_eq!(after(31), same(6, 6 + 31 * 4));
    assert_eq!(after(32), same(3, 4));
}

#[test]
fn a_place_is_found_by_its_three_bytes() {
    let hash = |bytes: &[u8]| hash(bytes, 0);
    assert_eq!(hash(b"\x01\x02\x03"), Some((1 << 10) | (2 << 5) | 3));
    assert_eq!(hash(b"\x00\xE1\x21"), Some((0xE1 << 5) ^ 0x21));
    // A bit two of the bytes have is in neither.
    assert_eq!(hash(b"\x01\x20\x00"), Some(0));
    assert_eq!(hash(b"\x00\x01\x20"), Some(0));
    // The bits past fifteen are folded onto the first ones.
    assert_eq!(hash(b"\xFF\x00\x00"), Some(0x7C00 | 0b111));
    assert_eq!(hash(b"\xFF\x00\x01"), Some(0x7C00 | 0b110));
    assert_eq!(hash(b"ab"), None);
}

#[test]
fn places_kept_from_one_block_to_the_next_find_what_new_ones_would() {
    // Bytes of four values, so that matches are found at every length, in
    // blocks of a few bytes and of many, with a window that is cut to what a
    // match reaches now and then, as a packer cuts it.
    let mut chance = lunarlight_testkit::Seeded::new(11);
    let mut window = Vec::new();
    let mut kept = Places::new();
    let mut matches = 0;
    for block in 0..400 {
        let from = window.len();
        let most = if block % 9 == 0 { 2_000 } else { 6 };
        for _ in 0..=chance.below(most) {
            window.push(b"abcd"[chance.below(4)]);
        }
        let found = kept.tokens(&window, from);
        assert_eq!(found, tokens(&window, from), "block {block}");
        matches += found
            .iter()
            .filter(|token| matches!(token, Token::Match { .. }))
            .count();
        if window.len() > 3_000 {
            let forgotten = window.len() - 1_000;
            window.drain(..forgotten);
            kept.forget(forgotten);
        }
    }
    assert!(matches > 1_000, "{matches} matches were found");
}

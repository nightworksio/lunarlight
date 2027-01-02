use regex::bytes::{Regex, RegexBuilder};
use serde_json::Value;

use super::*;
use lunarlight_testkit::every_text;

/// The rule as a regular expression engine reads it.
fn compiled() -> Regex {
    RegexBuilder::new(JWT).unicode(false).build().unwrap()
}

/// The tokens `pattern` finds in `text`, as its first group.
fn found(pattern: &Regex, text: &str) -> Vec<Range<usize>> {
    pattern
        .captures_iter(text.as_bytes())
        .filter_map(|captures| captures.get(1).map(|token| token.range()))
        .collect()
}

/// The tokens the scanner finds in `text`, one after another as the
/// withholder reads them.
fn scanned(text: &str) -> Vec<Range<usize>> {
    let mut tokens = Vec::new();
    let mut at = 0;
    while let Some(token) = jwt_in(text, at) {
        at = token.end;
        tokens.push(token);
    }
    tokens
}

/// Every string in `value`.
fn strings(value: &Value, into: &mut Vec<String>) {
    match value {
        Value::String(text) => into.push(text.clone()),
        Value::Array(values) => values.iter().for_each(|value| strings(value, into)),
        Value::Object(fields) => fields.values().for_each(|value| strings(value, into)),
        _ => {}
    }
}

/// Every string of the input of every vector of `component`, without its
/// seams.
fn inputs(component: &str) -> Vec<String> {
    let directory = format!("{}/../../vectors/{component}", env!("CARGO_MANIFEST_DIR"));
    let mut texts = Vec::new();
    for (_, text) in lunarlight_testkit::vectors::read(directory).unwrap() {
        let vector: Value =
            serde_json::from_str(&lunarlight_testkit::vectors::without_seams(&text)).unwrap();
        strings(&vector["input"], &mut texts);
    }
    texts
}

/// What a near miss of a token is made of, as every twin reads it.
fn pieces() -> Vec<String> {
    let tables: Value =
        serde_json::from_str(include_str!("../../../lunarlight-secret/tables.json")).unwrap();
    let pieces: Vec<String> = serde_json::from_value(tables["JWT_PIECES"].clone()).unwrap();
    assert!(pieces.len() > 10);
    pieces
}

/// The scanner finds what the pattern finds, token for token, in every text of
/// the vectors of the withholder and of `lunarlight-redact`, which takes the
/// pattern as its shape, and in every near miss of a token.
#[test]
fn the_scanner_finds_what_the_pattern_finds() {
    let pattern = compiled();
    let mut corpus = inputs("secret");
    corpus.extend(inputs("redact"));
    let vectors = corpus.len();
    let pieces = pieces();
    let pieces: Vec<&str> = pieces.iter().map(String::as_str).collect();
    corpus.extend(every_text(&pieces, 4));
    let mut tokens = 0;
    for text in &corpus {
        let found = found(&pattern, text);
        assert_eq!(scanned(text), found, "{text:?}");
        tokens += found.len();
    }
    assert!(vectors > 1_000 && tokens > 50, "{vectors} {tokens}");
}

#[test]
fn a_signed_and_an_encrypted_token_are_found_whole() {
    let header = "eyJhbGciOiJIUzI1NiJ9";
    let signed = format!("{header}.eyJzdWIiOiJ4In0.c2ln");
    let unsecured = "eyJhbGciOiJub25lIn0.eyJ4IjoxfQ.";
    let direct = "eyJhbGciOiJkaXIiLCJlbmMiOiJBMjU2R0NNIn0..aXY.Y3Q.dGFn";
    let wrapped = format!("{header}.a2V5.aXY.Y3Q.dGFn");
    for (text, token) in [
        (format!("the token {signed}. Next"), signed.as_str()),
        (unsecured.to_owned(), unsecured),
        (format!("({direct})"), direct),
        (format!("\"{wrapped}\""), wrapped.as_str()),
        (format!("a\\n{signed}"), signed.as_str()),
        (format!("t=%3D{signed}"), signed.as_str()),
        (
            format!("{{\\u0022jwt\\u0022:\\u0022{signed}\\u0022}}"),
            signed.as_str(),
        ),
        (format!("session-{signed}"), signed.as_str()),
        (format!("tok_{signed}"), signed.as_str()),
        (format!("my_app-session_{signed}"), signed.as_str()),
        (format!("_{signed}"), signed.as_str()),
        (format!("a b-{signed}"), signed.as_str()),
    ] {
        let found: Vec<&str> = scanned(&text)
            .into_iter()
            .map(|range| &text[range])
            .collect();
        assert_eq!(found, [token], "{text}");
    }
    for kept in [
        "eyJhbGciOiIif.eyJ4.c2ln",
        "eyJhbGciOiIifQ.c2ln.c2ln",
        "eyJhbGciOiIifQ..aXY.Y3Q",
        "eyJhbGciOiIifQ.a2V5..Y3Q.dGFn",
        "aeyJhbGciOiIifQ.eyJ4.c2ln",
        "\\xeyJhbGciOiIifQ.eyJ4.c2ln",
        "%0eyJhbGciOiIifQ.eyJ4.c2ln",
        "%0zeyJhbGciOiIifQ.eyJ4.c2ln",
        "\\u002eyJhbGciOiIifQ.eyJ4.c2ln",
        "\\v0022eyJhbGciOiIifQ.eyJ4.c2ln",
        "u0022eyJhbGciOiIifQ.eyJ4.c2ln",
        "x1234eyJhbGciOiIifQ.eyJ4.c2ln",
        "a_b-c_d-eyJhbGciOiIifQ.eyJ4.c2ln",
        "a-eyJhbGciOiIifQ-b",
        "-eyJhbGciOiIifQ.c2ln.c2ln",
    ] {
        assert_eq!(scanned(kept), Vec::<Range<usize>>::new(), "{kept}");
    }
}

/// Text that starts token after token, finishing them or not, is read in time
/// linear in its length.
#[test]
fn many_starts_of_a_token_are_read_in_time_linear_in_the_text() {
    let run = "eyJ".repeat(200_000);
    assert_eq!(scanned(&run), Vec::<Range<usize>>::new());
    let unfinished = "eyJhbGciOiIifQ..a.%0A".repeat(50_000);
    assert_eq!(scanned(&unfinished), Vec::<Range<usize>>::new());
    let finished = "eyJhbGciOiIifQ.eyJ.%0A".repeat(50_000);
    assert_eq!(scanned(&finished).len(), 50_000);
    // Each start glued to the one before by `-` or `_` may begin a token, and
    // the run is still read once.
    let glued = "-eyJ_eyJ".repeat(100_000);
    assert_eq!(scanned(&glued), Vec::<Range<usize>>::new());
    let named = format!("{}.eyJ", "a-eyJhbGciOiIifQ".repeat(50_000));
    assert_eq!(scanned(&named), Vec::<Range<usize>>::new());
    let words = format!("{}eyJhbGciOiIifQ.eyJ.", "a_".repeat(200_000));
    assert_eq!(scanned(&words), Vec::<Range<usize>>::new());
}

//! `http`'s byte ranges: a `Range` written and read, a `Content-Range`
//! read, how a server answers a range, and what came back held to what was
//! asked.
//!
//! These are the part of `http` a host's own client is worth handing over
//! for: a player that seeks and a download that goes on where it stopped
//! ask for the bytes from where they stand, and one that takes a server's
//! answer for them without holding it to what was asked plays or writes the
//! wrong bytes at the right place. The rest of `http` is a client's or a
//! server's, which a host has.
//!
//! Every position and every length is its decimal digits in a string, since
//! one may be past what a double holds. A range is written as `{ "first",
//! "last" }`, `{ "first" }` for every byte from there on, or
//! `{ "suffix" }` for the last so many bytes, and a `Content-Range` is read
//! as `{ "first", "last", "complete", "written" }`: `first` and `last` are
//! `null` in a `416`, which holds no part, and `complete` where the whole's
//! length is not known.
//!
//! A message is handed over as what these read of it, never whole: its
//! `Range` or its `Content-Range` among `headers`, a list of `[name,
//! value]`. A package leaves every other header out, as one may be a
//! credential.

use lunarlight_http::range::{self, Answer, MOST_RANGES, Part, Received};
use lunarlight_http::{
    ByteRange, ByteRangeError, ByteRanges, ContentRange, Headers, Method, Response,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};
use crate::object::{Object, read_object};

/// One range, as a host writes one: as [`read_range`] answers it, `null`
/// for each of the three it has none of.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asked {
    #[serde(default)]
    first: Option<String>,
    #[serde(default)]
    last: Option<String>,
    #[serde(default)]
    suffix: Option<String>,
}

/// What a server is asked for, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    method: String,
    headers: Vec<(String, String)>,
    length: String,
}

/// What came back, and what was asked, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Came {
    #[serde(default)]
    asked: Option<String>,
    status: u16,
    headers: Vec<(String, String)>,
}

/// The value of a `Range` that asks for the ranges `ranges` writes, a JSON
/// list of them: `bytes=100-149`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `ranges` is no list of ranges, one
/// of them asks for no byte or ends before it starts, or there are none or
/// more than [`MOST_RANGES`].
pub fn write_range(ranges: &str) -> Result<String, Failure> {
    let given: Vec<Object<Asked>> = read(ranges)?;
    // Counted before any is read; that there is one at least, the engine holds.
    if given.len() > MOST_RANGES {
        return Err(unnumbered());
    }
    let ranges = given
        .iter()
        .map(|Object(given)| asked(given))
        .collect::<Result<Vec<_>, _>>()?;
    let ranges = ByteRanges::new(ranges).ok_or_else(unnumbered)?;
    Ok(ranges.to_string())
}

/// The value `field` of a `Range`, read: `{ "ranges": [{ "first", "last",
/// "suffix" }], "written" }`, each of the three `null` where the range has
/// none, and `written` the value as every language writes it.
///
/// # Errors
///
/// A [`Failure`] of the field's own kind, `unit`, `malformed`, `number`,
/// `backwards` or `too_many`, with the byte it is `at` in its detail.
pub fn read_range(field: &str) -> Result<String, Failure> {
    let ranges = ByteRanges::read(field).map_err(|refused| unread(&refused))?;
    let shown = ranges.ranges().iter().map(|range| {
        json!({
            "first": range.first().map(decimal),
            "last": range.last().map(decimal),
            "suffix": range.suffix_length().map(decimal),
        })
    });
    let shown: Vec<Value> = shown.collect();
    Ok(written(
        &json!({ "ranges": shown, "written": ranges.to_string() }),
    ))
}

/// The value `field` of a `Content-Range`, read.
///
/// # Errors
///
/// A [`Failure`] of the field's own kind, `unit`, `malformed`, `number`,
/// `backwards` or `beyond`, with the byte it is `at` in its detail.
pub fn read_content_range(field: &str) -> Result<String, Failure> {
    let range = ContentRange::read(field).map_err(|refused| unread(&refused))?;
    Ok(written(&content(range)))
}

/// How a server answers the request `request` writes, `{ "method",
/// "headers", "length" }`, for a whole of `length` bytes: `{ "status",
/// "content_range", "part": { "first", "last", "length" } }`, the last two
/// `null` where it has none.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `request` is not JSON of its
/// shape, or its length is no whole number of 64 bits.
pub fn answer_range(request: &str) -> Result<String, Failure> {
    let given: Request = read_object(request)?;
    let length = number(&given.length)?;
    // A range is defined for `GET` alone, so every other method is answered
    // the whole, one the crate has no name for among them.
    let method = if given.method == Method::Get.as_str() {
        Method::Get
    } else {
        Method::Head
    };
    let answer = range::answer(method, &Headers::received(given.headers), length);
    let part = match answer {
        Answer::Part(range) => range.part(),
        Answer::Whole | Answer::Unsatisfiable(_) => None,
    };
    Ok(written(&json!({
        "status": answer.status(),
        "content_range": answer.content_range().map(|range| range.to_string()),
        "part": part.map(|part| json!({
            "first": decimal(part.first()),
            "last": decimal(part.last()),
            "length": decimal(part.length()),
        })),
    })))
}

/// Holds what came back to what was asked: `came` writes `{ "asked",
/// "status", "headers" }`, `asked` the value of the `Range` that was sent,
/// of one range, or `null` where none was. The answer is `"whole"`, or the
/// `Content-Range` of the part.
///
/// # Errors
///
/// A [`Failure`] of the answer's own kind where it is not what was asked
/// for: `partial`, `whole`, `unsatisfiable`, `status`, `content_range` or
/// `other_part`; and of kind `request` where `came` is not JSON of its
/// shape, or `asked` is no `Range` of one range.
pub fn received_range(came: &str) -> Result<String, Failure> {
    let given: Came = read_object(came)?;
    let asked = given.asked.as_deref().map(sent).transpose()?;
    // The body is the host's to keep: nothing here reads it.
    let response = Response::new(given.status, Headers::received(given.headers), "");
    match range::received(asked, &response) {
        Ok(Received::Whole) => Ok(written(&"whole")),
        Ok(Received::Part(range)) => Ok(written(&content(range))),
        Err(refused) => Err(Failure::new(refused.kind(), refused)),
    }
}

/// The one range of the `Range` that was sent.
fn sent(field: &str) -> Result<ByteRange, Failure> {
    let ranges = ByteRanges::read(field).ok();
    match ranges.as_ref().map(ByteRanges::ranges) {
        Some([range]) => Ok(*range),
        _ => Err(Failure::new(
            Failure::REQUEST,
            "what was asked is no Range of one range",
        )),
    }
}

/// The range a host wrote.
fn asked(given: &Asked) -> Result<ByteRange, Failure> {
    let read = |digits: Option<&str>| digits.map(number).transpose();
    let range = match (
        read(given.first.as_deref())?,
        read(given.last.as_deref())?,
        read(given.suffix.as_deref())?,
    ) {
        (Some(first), None, None) => Some(ByteRange::starting_at(first)),
        (Some(first), Some(last), None) => ByteRange::span(first, last),
        (None, None, Some(length)) => ByteRange::suffix(length),
        _ => None,
    };
    range.ok_or_else(|| {
        Failure::new(
            Failure::REQUEST,
            "a range is from a byte on, from a byte to one no earlier, or the last bytes, one at least",
        )
    })
}

/// The whole number `digits` writes: digits alone, as a position is written
/// in a field, and no sign.
fn number(digits: &str) -> Result<u64, Failure> {
    let plain = digits.bytes().all(|byte| byte.is_ascii_digit());
    digits
        .parse()
        .ok()
        .filter(|_| plain)
        .ok_or_else(|| Failure::new(Failure::REQUEST, "a byte is a whole number of 64 bits"))
}

/// A number of ranges no `Range` is written with.
fn unnumbered() -> Failure {
    Failure::new(
        Failure::REQUEST,
        format_args!("a Range names 1 to {MOST_RANGES} ranges"),
    )
}

/// A field that is not read, as a host is told it.
fn unread(refused: &ByteRangeError) -> Failure {
    Failure::new(refused.kind(), refused).with("at", refused.at())
}

/// A `Content-Range`, as a host is shown it.
fn content(range: ContentRange) -> Value {
    let part: Option<Part> = range.part();
    json!({
        "first": part.map(|part| decimal(part.first())),
        "last": part.map(|part| decimal(part.last())),
        "complete": range.complete().map(decimal),
        "written": range.to_string(),
    })
}

/// A position or a length as it crosses: its decimal digits.
fn decimal(position: u64) -> String {
    position.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The kind and the message `result` is refused with.
    fn refused(result: Result<String, Failure>) -> (&'static str, String) {
        let failure = result.unwrap_err();
        (failure.kind, failure.message)
    }

    #[test]
    fn a_range_is_written_from_a_byte_on_to_a_byte_or_as_the_last_bytes() {
        assert_eq!(
            write_range(r#"[{ "first": "100" }]"#).as_deref(),
            Ok("bytes=100-")
        );
        assert_eq!(
            write_range(r#"[{ "first": "0", "last": "0" }, { "suffix": "500" }]"#).as_deref(),
            Ok("bytes=0-0, -500")
        );
        assert_eq!(
            write_range(r#"[{ "first": "18446744073709551615" }]"#).as_deref(),
            Ok("bytes=18446744073709551615-")
        );
    }

    #[test]
    fn a_range_that_asks_for_no_byte_is_the_callers_mistake() {
        let said = "a range is from a byte on, from a byte to one no earlier, or the last bytes, one at least";
        for given in [
            "[{}]",
            r#"[{ "last": "9" }]"#,
            r#"[{ "first": "9", "last": "8" }]"#,
            r#"[{ "suffix": "0" }]"#,
            r#"[{ "first": "1", "suffix": "2" }]"#,
        ] {
            assert_eq!(refused(write_range(given)), ("request", said.to_owned()));
        }
        for digits in ["", "+5", "-5", " 5", "1e3", "18446744073709551616"] {
            assert_eq!(
                refused(write_range(
                    &json!([{ "first": "0" }, { "first": digits }]).to_string()
                )),
                ("request", "a byte is a whole number of 64 bits".to_owned())
            );
        }
        assert_eq!(refused(write_range("{}")).0, "request");
        assert_eq!(refused(write_range(r#"[{ "from": "1" }]"#)).0, "request");
        assert_eq!(refused(write_range(r#"[["1", "2"]]"#)).0, "request");
    }

    #[test]
    fn a_range_names_one_range_at_least_and_no_more_than_are_read() {
        let many = |count: usize| json!(vec![json!({ "first": "1" }); count]).to_string();
        let said = ("request", "a Range names 1 to 100 ranges".to_owned());
        assert_eq!(refused(write_range("[]")), said);
        assert_eq!(refused(write_range(&many(MOST_RANGES + 1))), said);
        let most = write_range(&many(MOST_RANGES)).unwrap();
        assert!(read_range(&most).is_ok());
    }

    #[test]
    fn a_field_that_is_not_read_says_where() {
        for refused in [read_range("bytes=1-x"), read_content_range("bytes 1-x/9")] {
            let failure = refused.unwrap_err();
            assert_eq!(failure.kind, "malformed");
            assert_eq!(failure.detail["at"], 8);
        }
    }

    #[test]
    fn a_method_with_no_name_here_is_answered_the_whole() {
        let answered = |method: &str| -> Value {
            let request =
                json!({ "method": method, "headers": [["Range", "bytes=0-1"]], "length": "9" });
            serde_json::from_str(&answer_range(&request.to_string()).unwrap()).unwrap()
        };
        assert_eq!(answered("GET")["status"], 206);
        for method in ["QUERY", "get", "HEAD"] {
            assert_eq!(
                answered(method),
                json!({ "status": 200, "content_range": null, "part": null })
            );
        }
        let lengthless = r#"{ "method": "GET", "headers": [], "length": "" }"#;
        assert_eq!(refused(answer_range(lengthless)).0, "request");
        assert_eq!(refused(answer_range("{}")).0, "request");
        assert_eq!(refused(answer_range(r#"["GET", [], "9"]"#)).0, "request");
    }

    #[test]
    fn what_was_asked_is_one_range() {
        let came = |asked: Value| {
            json!({ "asked": asked, "status": 206, "headers": [["content-range", "bytes 0-1/9"]] })
                .to_string()
        };
        assert!(received_range(&came(json!("bytes=0-1"))).is_ok());
        assert_eq!(refused(received_range(&came(Value::Null))).0, "partial");
        for asked in ["0-1", "bytes=0-1, 4-5", "items=0-1"] {
            assert_eq!(
                refused(received_range(&came(json!(asked)))),
                (
                    "request",
                    "what was asked is no Range of one range".to_owned()
                )
            );
        }
        assert_eq!(refused(received_range("[null, 200, []]")).0, "request");
    }
}

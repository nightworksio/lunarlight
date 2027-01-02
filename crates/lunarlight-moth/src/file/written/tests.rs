use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use http::{Method, StatusCode};
use lunarlight_testkit::answered;

use super::*;
use crate::{App, FileAsked, Limits, StreamBounds, TestAnswer, TestHost};

/// The bytes of the tests' file.
const DIGITS: &[u8] = b"0123456789";

/// Writes [`DIGITS`] from `first`, three at a time, as far as `held` of them.
async fn digits(first: u64, mut writer: PieceWriter, held: usize) -> Result<(), BodyError> {
    let mut first = usize::try_from(first).unwrap();
    while let Some(left @ 1..) = writer.left() {
        let most = usize::try_from(left).unwrap().min(3);
        let held: Vec<u8> = DIGITS[..held]
            .iter()
            .skip(first)
            .take(most)
            .copied()
            .collect();
        if held.is_empty() {
            break;
        }
        first = first.saturating_add(held.len());
        writer.send(held).await?;
    }
    writer.end()
}

/// A host of an application that answers `/` with the file, of which `held`
/// bytes are there to be read, and lets an answer have `most` bytes.
fn host(held: usize, most: u64) -> TestHost<()> {
    let file = move |answer: AnswerStream, asked: FileAsked| async move {
        let file = File::written(answer, 10, move |first, writer| digits(first, writer, held));
        let file = file
            .media("text/csv")?
            .etag("\"v1\"")?
            .attachment("a.csv")?;
        Ok::<_, FileError>(file.asked(asked))
    };
    let bounds = StreamBounds::new(most, Duration::from_secs(9));
    let app = App::new(())
        .get("/", file)
        .unwrap()
        .limits(Limits::new().writing(bounds));
    answered(TestHost::start(app)).unwrap().unwrap()
}

/// What `host` answers a request of `method` with `headers`.
fn asked(host: &TestHost<()>, method: Method, headers: &[(&str, &str)]) -> TestAnswer {
    let asking = headers
        .iter()
        .fold(host.request(method, "/"), |asking, (name, value)| {
            asking.header(name, value)
        });
    asking.answer().unwrap()
}

#[test]
fn a_file_is_written_as_it_is_sent_whole_or_the_part_that_was_asked_for() {
    let host = host(10, 10);
    let whole = asked(&host, Method::GET, &[]);
    assert_eq!(whole.broke_off(), None);
    let whole = whole.into_response();
    assert_eq!(
        (whole.status(), whole.body().as_slice()),
        (StatusCode::OK, DIGITS)
    );
    let header = |name: &str| whole.headers()[name].to_str().unwrap().to_owned();
    assert_eq!(header("content-length"), "10");
    assert_eq!(header("content-type"), "text/csv");
    assert_eq!(header("etag"), "\"v1\"");
    assert_eq!(header("accept-ranges"), "bytes");
    assert_eq!(header("x-content-type-options"), "nosniff");
    assert!(header("content-disposition").starts_with("attachment"));
    for (range, body, said) in [
        ("bytes=2-8", "2345678", "bytes 2-8/10"),
        ("bytes=9-", "9", "bytes 9-9/10"),
        ("bytes=-4", "6789", "bytes 6-9/10"),
    ] {
        let part = asked(&host, Method::GET, &[("range", range)]).into_response();
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(part.body(), body.as_bytes());
        assert_eq!(part.headers()["content-range"], said);
        assert_eq!(part.headers()["content-length"], body.len().to_string());
    }
}

#[test]
fn a_file_that_ends_before_it_was_said_to_breaks_its_answer_off() {
    let short = asked(&host(8, 10), Method::GET, &[]);
    assert_eq!(short.broke_off(), Some(BodyError::Broken));
    assert_eq!(short.into_response().body(), b"01234567");
}

#[test]
fn what_is_longer_than_an_answer_may_be_is_refused_before_its_head() {
    let host = host(10, 9);
    let refused = asked(&host, Method::GET, &[]).into_response();
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let part = asked(&host, Method::GET, &[("range", "bytes=1-")]).into_response();
    assert_eq!((part.status().as_u16(), part.body().len()), (206, 9));
    // It is told how long the file is, to ask for its parts by.
    let head = asked(&host, Method::HEAD, &[]).into_response();
    assert_eq!(head.status(), StatusCode::OK);
    assert_eq!(head.headers()["content-length"], "10");
}

#[test]
fn a_file_is_not_written_where_no_byte_of_it_is_sent() {
    let written = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&written);
    let file = move |answer: AnswerStream, asked: FileAsked| {
        let count = Arc::clone(&count);
        async move {
            let file = File::written(answer, 10, move |first, writer| {
                count.fetch_add(1, Ordering::Relaxed);
                digits(first, writer, 10)
            });
            file.etag("\"v1\"").map(|file| file.asked(asked))
        }
    };
    let host = answered(TestHost::start(App::new(()).get("/", file).unwrap()));
    let host = host.unwrap().unwrap();
    for (header, status) in [
        (("if-none-match", "\"v1\""), 304),
        (("if-match", "\"v2\""), 412),
        (("range", "bytes=10-"), 416),
    ] {
        let answer = asked(&host, Method::GET, &[header]).into_response();
        assert_eq!((answer.status().as_u16(), answer.body().len()), (status, 0));
        assert_eq!(written.load(Ordering::Relaxed), 0, "{header:?}");
    }
    let held = asked(&host, Method::GET, &[("if-none-match", "\"v1\"")]).into_response();
    assert_eq!(held.headers()["etag"], "\"v1\"");
    asked(&host, Method::GET, &[]);
    assert_eq!(written.load(Ordering::Relaxed), 1);
}

#[test]
fn a_file_written_shows_its_length_and_its_type_alone() {
    let shown = move |answer: AnswerStream| async move {
        let file = File::written(answer, 7, |_, writer| std::future::ready(writer.end()));
        format!("{:?}", file.attachment("secret-plan.txt").unwrap())
    };
    let host = answered(TestHost::start(App::new(()).get("/", shown).unwrap()));
    let shown = asked(&host.unwrap().unwrap(), Method::GET, &[]);
    let said = "File { bytes: 7, media: \"application/octet-stream\", .. }";
    shown.text(said).unwrap();
}

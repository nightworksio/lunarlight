//! How an answer is read: by its status, into a type of the application's.

use std::fmt;
use std::marker::PhantomData;

use lunarlight_json::strict;
use lunarlight_json::{Options, parse_unique};
use serde::de::DeserializeOwned;

use crate::error::ClientError;

/// How the answer to a question is read.
///
/// [`Json`] reads a success, and [`Or`] one status more. An application that
/// reads another form, a file's bytes say, implements it.
pub trait Reading {
    /// What an answer is read as.
    type Answer: Send;

    /// The answer of `status` whose body is `body`, or nothing where it is
    /// none of this reading's, and so a failure. A problem is never asked
    /// after: it is a failure on any status.
    fn read(&self, status: u16, body: &[u8]) -> Option<Result<Self::Answer, ClientError>>;
}

/// JSON of `T`, on any status of success. An answer with no body is read as
/// `null`, so `()` is what a `204` answers with.
pub struct Json<T>(PhantomData<fn() -> T>);

impl<T> Json<T> {
    /// The reading.
    pub(crate) const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> fmt::Debug for Json<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Json")
    }
}

impl<T: DeserializeOwned + Send> Reading for Json<T> {
    type Answer = T;

    fn read(&self, status: u16, body: &[u8]) -> Option<Result<T, ClientError>> {
        (200..=299).contains(&status).then(|| json(status, body))
    }
}

/// What `R` reads, or JSON of `T` on one status more.
#[derive(Debug)]
pub struct Or<R, T> {
    first: R,
    status: u16,
    other: PhantomData<fn() -> T>,
}

impl<R, T> Or<R, T> {
    /// What `first` reads, but `status` as `T`.
    pub(crate) const fn new(first: R, status: u16) -> Self {
        Self {
            first,
            status,
            other: PhantomData,
        }
    }
}

impl<R: Reading, T: DeserializeOwned + Send> Reading for Or<R, T> {
    type Answer = Either<R::Answer, T>;

    fn read(&self, status: u16, body: &[u8]) -> Option<Result<Self::Answer, ClientError>> {
        if status == self.status {
            return Some(json(status, body).map(Either::Other));
        }
        let first = self.first.read(status, body)?;
        Some(first.map(Either::Answer))
    }
}

/// The answer to a question that reads a status beside its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Either<A, B> {
    /// What the question reads.
    Answer(A),
    /// What it reads on the status beside, as [`Ask::or`](crate::Ask::or)
    /// names it.
    Other(B),
}

/// `body` read as JSON of `T`, an empty one as `null`, as `json`'s reader
/// of a stranger's text reads it: first with each key of an object once,
/// then each struct from an object alone.
///
/// Of two members with one key `serde_json` keeps the later and other
/// readers the first, so an answer that has one would say one thing to the
/// application and another to a reader beside it. The body was bounded by
/// the question before it came here, so it is read within as many bytes as
/// it has, and as deep as `serde_json` reads.
fn json<T: DeserializeOwned>(status: u16, body: &[u8]) -> Result<T, ClientError> {
    let body = if body.is_empty() {
        b"null".as_slice()
    } else {
        body
    };
    let off = |at: usize| {
        let (line, column) = placed(body, at);
        ClientError::placed(status, line, column)
    };
    let text = std::str::from_utf8(body).map_err(|error| off(error.valid_up_to()))?;
    let within = lunarlight_json::Limits::new().bytes(body.len());
    parse_unique(text, &Options::new().limits(within)).map_err(|refused| off(refused.at()))?;
    strict::from_slice(body).map_err(|error| ClientError::unreadable(status, &error))
}

/// The line and the column of the byte at `at` of `body`, each counted from
/// 1 and the column in bytes, a line ending at `\n`, as `serde_json` counts
/// where it stops, so that a place is told alike whichever reader stopped.
fn placed(body: &[u8], at: usize) -> (usize, usize) {
    let before = body.get(..at).unwrap_or(body);
    let lines = before.iter().filter(|byte| **byte == b'\n').count();
    let start = before
        .iter()
        .rposition(|byte| *byte == b'\n')
        .map_or(0, |end| end + 1);
    (lines + 1, before.len() - start + 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Kind;

    /// What `reading` makes of an answer: nothing, or it, or the kind it
    /// fails by.
    fn read<R: Reading>(reading: &R, status: u16, body: &str) -> Option<Result<R::Answer, Kind>> {
        let read = reading.read(status, body.as_bytes());
        read.map(|read| read.map_err(|error| error.reason()))
    }

    #[test]
    fn a_success_alone_is_read_as_its_type() {
        let number = Json::<u8>::new();
        for status in [200, 201, 299] {
            assert_eq!(read(&number, status, "7"), Some(Ok(7)), "{status}");
        }
        for status in [199, 300, 404] {
            assert_eq!(read(&number, status, "7"), None, "{status}");
        }
        assert_eq!(read(&number, 200, "\"7\""), Some(Err(Kind::Unreadable)));
        assert_eq!(read(&number, 200, ""), Some(Err(Kind::Unreadable)));
        assert_eq!(read(&Json::<()>::new(), 204, ""), Some(Ok(())));
        assert_eq!(format!("{number:?}"), "Json");
    }

    /// An answer is read as a stranger's text: a key written twice, at any
    /// depth, is refused where the later one starts, and so is what is no
    /// UTF-8 where it stops being so, and a struct written as a list.
    #[test]
    fn an_answer_names_each_member_once_and_is_told_where_it_is_off() {
        #[derive(Debug, PartialEq, serde::Deserialize)]
        struct Note {
            id: u8,
        }
        let note = Json::<Note>::new();
        assert_eq!(read(&note, 200, r#"{"id": 7}"#), Some(Ok(Note { id: 7 })));
        let said = |body: &[u8]| match note.read(200, body) {
            Some(Err(error)) => error.to_string(),
            _ => String::new(),
        };
        assert_eq!(
            said(b"{\n\"id\":1,\"id\":2}"),
            "the answer is not of its type, with 200: line 2, column 8"
        );
        assert_eq!(
            said(b"{\"a\": [{\"b\": 1, \"b\": 1}], \"id\": 7}"),
            "the answer is not of its type, with 200: line 1, column 17"
        );
        assert_eq!(
            said(b"{\"id\": 7,\n \"n\": \"\xff\"}"),
            "the answer is not of its type, with 200: line 2, column 8"
        );
        assert_eq!(read(&note, 200, "[7]"), Some(Err(Kind::Unreadable)));
        assert_eq!(placed(b"ab\ncd\nef", 7), (3, 2));
        assert_eq!(placed(b"ab", 9), (1, 3));
    }

    #[test]
    fn a_status_beside_is_read_as_a_type_of_its_own_and_so_are_two() {
        let two = Or::<_, bool>::new(Or::<_, String>::new(Json::<u8>::new(), 409), 412);
        let first = |answer| Some(Ok(Either::Answer(answer)));
        assert_eq!(read(&two, 200, "7"), first(Either::Answer(7)));
        assert_eq!(
            read(&two, 409, "\"a\""),
            first(Either::Other("a".to_owned()))
        );
        assert_eq!(read(&two, 412, "true"), Some(Ok(Either::Other(true))));
        assert_eq!(read(&two, 412, "7"), Some(Err(Kind::Unreadable)));
        assert_eq!(read(&two, 404, "7"), None);
        // The last named of a status is what it is read as.
        let again = Or::<_, bool>::new(Json::<u8>::new(), 200);
        assert_eq!(read(&again, 200, "true"), Some(Ok(Either::Other(true))));
    }
}

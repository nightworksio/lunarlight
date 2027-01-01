//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// An object is one of JSON: names with values.
pub(crate) const fn wanted_object() -> Message<'static> {
    Message::plain("cassette.wanted.object", "an object")
}

/// A list is one of JSON.
pub(crate) const fn wanted_list() -> Message<'static> {
    Message::plain("cassette.wanted.list", "a list")
}

/// It is how a time is written, as in 2027-01-15T08:00:00Z.
pub(crate) const fn wanted_time() -> Message<'static> {
    Message::plain("cassette.wanted.time", "a time in UTC and whole seconds")
}

/// The kind is the name of a way a request goes unanswered, such as `timed_out`.
pub(crate) const fn wanted_failure() -> Message<'static> {
    Message::plain("cassette.wanted.failure", "a kind of failure")
}

/// A request was answered, or it failed.
pub(crate) const fn wanted_answer() -> Message<'static> {
    Message::plain("cassette.wanted.answer", "a request with either a response or a failure")
}

/// The method is that of a request of HTTP, such as GET.
pub(crate) const fn wanted_method() -> Message<'static> {
    Message::plain("cassette.wanted.method", "a method")
}

/// A login is a name and a password before the host of a URL, and a fragment what follows the #.
pub(crate) const fn wanted_url() -> Message<'static> {
    Message::plain("cassette.wanted.url", "an absolute URL without a login or a fragment")
}

/// It is how long a request took.
pub(crate) const fn wanted_milliseconds() -> Message<'static> {
    Message::plain("cassette.wanted.milliseconds", "a number of milliseconds")
}

/// The status is the number a service answers with, such as 200.
pub(crate) const fn wanted_status() -> Message<'static> {
    Message::plain("cassette.wanted.status", "a status code")
}

/// The status is the number a service answers with. A final one is 200 or higher.
pub(crate) const fn wanted_final_status() -> Message<'static> {
    Message::plain("cassette.wanted.final_status", "a final status code")
}

/// A header is a line of a request or an answer, and the words between the marks how one is written.
pub(crate) const fn wanted_header() -> Message<'static> {
    Message::plain("cassette.wanted.header", "a header, as `Name: value`")
}

/// `Content-Length` is the name of a header, a line of a request or an answer, and a body what follows the headers.
pub(crate) const fn wanted_no_length() -> Message<'static> {
    Message::plain("cassette.wanted.no_length", "without `Content-Length`, which an empty body alone has")
}

/// `Content-Encoding` is the name of a header, a line of a request or an answer.
pub(crate) const fn wanted_no_encoding() -> Message<'static> {
    Message::plain("cassette.wanted.no_encoding", "without `Content-Encoding`, which a text has not")
}

/// `true` is a value of JSON, and stays as it is.
pub(crate) const fn wanted_true() -> Message<'static> {
    Message::plain("cassette.wanted.true", "`true`")
}

/// The body of a request or an answer is written as pieces of text.
pub(crate) const fn wanted_piece() -> Message<'static> {
    Message::plain("cassette.wanted.piece", "a piece of text")
}

/// Base64 is a way to write bytes as text.
pub(crate) const fn wanted_base64() -> Message<'static> {
    Message::plain("cassette.wanted.base64", "bytes in base64")
}

/// A body is what a request or an answer holds after its headers.
pub(crate) const fn wanted_omitted() -> Message<'static> {
    Message::plain("cassette.wanted.omitted", "a reason to leave a body out")
}

/// A body is what a request or an answer holds after its headers. The names stay as they are.
pub(crate) const fn wanted_body() -> Message<'static> {
    Message::plain("cassette.wanted.body", "a body in one of its forms: `text`, `base64` or `omitted`")
}

/// A cassette is a file of requests and their answers, which a test is run against again.
pub(crate) fn read_too_long(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = if limit.get() == 1 {
        String::from("the cassette is longer than 1 byte")
    } else {
        format!("the cassette is longer than {limit} bytes")
    };
    Message::new("cassette.read.too_long", english)
        .public("limit", limit)
}

/// JSON is the format a cassette is written in.
pub(crate) const fn read_not_json() -> Message<'static> {
    Message::plain("cassette.read.not_json", "the cassette is not JSON")
}

/// The versions are numbers of the format, and not of a program.
pub(crate) fn read_version(found: impl Into<Whole>, version: impl Into<Whole>) -> Message<'static> {
    let found: Whole = found.into();
    let version: Whole = version.into();
    let english = format!("the cassette is of version {found}, and this reads version {version} only");
    Message::new("cassette.read.version", english)
        .public("found", found)
        .public("version", version)
}

/// The version is a number of the format, and not of a program.
pub(crate) fn read_no_version(version: impl Into<Whole>) -> Message<'static> {
    let version: Whole = version.into();
    let english = format!("the cassette says no version that is a whole number, and this reads version {version} only");
    Message::new("cassette.read.no_version", english)
        .public("version", version)
}

/// The place is a path in the file, such as `exchanges[0].request.url`. Wanted is one of the messages under `wanted`.
pub(crate) fn read_invalid<'m>(place: &'m str, wanted: &'m dyn Says) -> Message<'m> {
    let english = format!("{place} in the cassette is not {wanted}");
    Message::new("cassette.read.invalid", english)
        .public("place", place)
        .public("wanted", wanted.said())
}

/// What is the message `read.invalid`. The name is one of the format's own.
pub(crate) fn read_meant<'m>(what: &'m dyn Says, meant: &'m str) -> Message<'m> {
    let english = format!("{what}; did you mean `{meant}`?");
    Message::new("cassette.read.meant", english)
        .public("what", what.said())
        .public("meant", meant)
}

/// A credential is a text a program proves itself by, such as a key. The places are lines, each saying where one is, in English.
pub(crate) fn refused_leak(places: &str) -> Message<'_> {
    let english = format!("the cassette would hold a credential:{places}");
    Message::new("cassette.refused.leak", english)
        .private("places", places)
}

/// The reason is that of the program that takes credentials out of a text, in English.
pub(crate) fn refused_rules(why: &str) -> Message<'_> {
    let english = String::from(why);
    Message::new("cassette.refused.rules", english)
        .private("why", why)
}

/// The places say where in a recording a credential is, in English.
#[cfg(feature = "problem")]
pub(crate) fn places(places: &str) -> Message<'_> {
    let english = String::from(places);
    Message::new("cassette.places", english)
        .private("places", places)
}

/// An exchange is a request with its answer, and its number counts from 0.
pub(crate) fn place_url(exchange: impl Into<Whole>) -> Message<'static> {
    let exchange: Whole = exchange.into();
    let english = format!("exchange {exchange}, in the URL");
    Message::new("cassette.place.url", english)
        .public("exchange", exchange)
}

/// An exchange is a request with its answer, and its number counts from 0. The name is that of a header, a line of a request or an answer.
pub(crate) fn place_header_request(exchange: impl Into<Whole>, name: &str) -> Message<'_> {
    let exchange: Whole = exchange.into();
    let english = format!("exchange {exchange}, in a header of the request: {name}");
    Message::new("cassette.place.header.request", english)
        .public("exchange", exchange)
        .private("name", name)
}

/// An exchange is a request with its answer, and its number counts from 0. The name is that of a header, a line of a request or an answer.
pub(crate) fn place_header_response(exchange: impl Into<Whole>, name: &str) -> Message<'_> {
    let exchange: Whole = exchange.into();
    let english = format!("exchange {exchange}, in a header of the response: {name}");
    Message::new("cassette.place.header.response", english)
        .public("exchange", exchange)
        .private("name", name)
}

/// An exchange is a request with its answer, and its number counts from 0. A body is what follows the headers.
pub(crate) fn place_body_request(exchange: impl Into<Whole>) -> Message<'static> {
    let exchange: Whole = exchange.into();
    let english = format!("exchange {exchange}, in the body of the request");
    Message::new("cassette.place.body.request", english)
        .public("exchange", exchange)
}

/// An exchange is a request with its answer, and its number counts from 0. A body is what follows the headers.
pub(crate) fn place_body_response(exchange: impl Into<Whole>) -> Message<'static> {
    let exchange: Whole = exchange.into();
    let english = format!("exchange {exchange}, in the body of the response");
    Message::new("cassette.place.body.response", english)
        .public("exchange", exchange)
}

/// A cassette is a file of requests and their answers, which a test is run against again. The lines name each request that differs, in English.
pub(crate) fn strayed_differs(lines: &str) -> Message<'_> {
    let english = format!("what was asked is not what the cassette holds{lines}");
    Message::new("cassette.strayed.differs", english)
        .private("lines", lines)
}

/// A cassette is a file of requests and their answers, which a test is run against again. The request is a method and a URL.
pub(crate) fn strayed_unmatched(request: &str) -> Message<'_> {
    let english = format!("asked, and not recorded: {request}");
    Message::new("cassette.strayed.unmatched", english)
        .private("request", request)
}

/// A cassette is a file of requests and their answers, which a test is run against again. The request is a method and a URL. An exchange is a request with its answer, and its number counts from 0.
pub(crate) fn strayed_unused(request: &str, exchange: impl Into<Whole>) -> Message<'_> {
    let exchange: Whole = exchange.into();
    let english = format!("recorded, and not asked: {request} (exchange {exchange})");
    Message::new("cassette.strayed.unused", english)
        .private("request", request)
        .public("exchange", exchange)
}

/// A cassette is a file of requests and their answers, which a test is run against again.
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_what() -> Sentence<'static> {
    Sentence::plain("cassette.explained.read.what", "The cassette could not be read.")
}

/// A cassette is a file of requests and their answers, which a test is run against again.
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_means() -> Sentence<'static> {
    Sentence::plain("cassette.explained.read.means", "Nothing is replayed from it.")
}

/// An exchange is a request with its answer.
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_shorter() -> Sentence<'static> {
    Sentence::plain("cassette.explained.read.shorter", "Record fewer exchanges in one cassette.")
}

/// It is said of a file that is not whole.
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_cut_off() -> Sentence<'static> {
    Sentence::plain("cassette.explained.read.cut_off", "Record the cassette again: it was cut off, or changed by hand.")
}

/// The version is that of the program that wrote the file.
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_other_version() -> Sentence<'static> {
    Sentence::plain("cassette.explained.read.other_version", "Record the cassette again, or read it with the version that wrote it.")
}

/// The part is the one the detail names, a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_read_correct() -> Sentence<'static> {
    Sentence::plain("cassette.explained.read.correct", "Record the cassette again, or correct that part of it.")
}

/// A recording is what a cassette is made of.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.means", "The recording was not handed over, so no file holds it.")
}

/// A credential is a text a program proves itself by, such as a key.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_leak_what() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.leak.what", "The recording would still hold a credential.")
}

/// The scrubber takes secrets out of a recording. An exchange is a request with its answer.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_leak_todo() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.leak.todo", "Hand the scrubber the secret as it is written there, or leave that exchange out.")
}

/// The rules say what is taken out of a recording.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_rules_what() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.rules.what", "The rules the recording is scrubbed by cannot be used.")
}

/// The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_rules_todo() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.rules.todo", "Change the rule the detail names, then record again.")
}

/// A reader is a program that reads a cassette.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_format_what() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.format.what", "The recording is not a cassette a reader takes.")
}

/// A recorder is the program that writes a cassette, and a reader one that reads it.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_format_todo() -> Sentence<'static> {
    Sentence::plain("cassette.explained.refused.format.todo", "Record again, and report this if it happens again: a recorder writes what a reader takes.")
}

/// A cassette is a file of requests and their answers, which a test is run against again.
#[cfg(feature = "problem")]
pub(crate) const fn explained_strayed_what() -> Sentence<'static> {
    Sentence::plain("cassette.explained.strayed.what", "What the test asked is not what the cassette holds.")
}

/// An exchange is a request with its answer.
#[cfg(feature = "problem")]
pub(crate) const fn explained_strayed_means() -> Sentence<'static> {
    Sentence::plain("cassette.explained.strayed.means", "The test did not run against the exchanges that were recorded.")
}

/// The code is that of the program under test.
#[cfg(feature = "problem")]
pub(crate) const fn explained_strayed_todo() -> Sentence<'static> {
    Sentence::plain("cassette.explained.strayed.todo", "Record the cassette again where the code asks something new, or correct the code where it should not.")
}

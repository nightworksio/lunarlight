//! What a forge answered: a body to read, or a refusal told by its kind.

use jiff::Timestamp;
use lunarlight_http::{Response, TooLong, status};
use lunarlight_json::strict::{self, Strict};
use lunarlight_secret::withheld::Quoted;
use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::api::Forge;
use crate::error::{Error, Kind};
use crate::repository::MOST_NUMBER;

/// The most characters of what a forge said of a refusal that are kept: a
/// sentence or two, and never a page.
pub const MOST_SAID: usize = 512;

/// The body of `response` where it answered what was asked, a success read
/// whole; else the refusal it is.
///
/// # Errors
///
/// As [`refused`] says, and [`Kind::TooLong`] where the body was longer
/// than was read, naming the limit that held.
pub(crate) fn checked(forge: Forge, response: &Response) -> Result<&[u8], Error> {
    if !response.succeeded() {
        return Err(refused(forge, response));
    }
    response
        .body
        .as_deref()
        .ok_or_else(|| TooLong::new(response.most).into())
}

/// The status a forge answers a write whose condition, such as an
/// `If-Match`, failed.
const PRECONDITION_FAILED: u16 = 412;

/// The body of `response` to a write that is compared with what the branch
/// holds, where it succeeded; else the refusal it is.
///
/// A conflict is told by each forge's own statuses: `409` and `412` on
/// every forge; `422` on GitHub and Forgejo, which GitHub answers a file
/// made where one is, or a branch moved on from the head a commit was made
/// on, and Forgejo a sha that is not the file's; and `400` on GitLab, which
/// it answers a file made where one is or changed since the commit named,
/// and on Forgejo, which answers it a file removed at another sha. A `404`
/// is what the write names not there.
///
/// # Errors
///
/// [`Kind::Conflict`] and [`Kind::Missing`] as above, and as [`checked`]
/// says otherwise.
pub(crate) fn written(forge: Forge, response: &Response) -> Result<&[u8], Error> {
    let kind = match (forge, response.status) {
        (_, status::CONFLICT | PRECONDITION_FAILED)
        | (Forge::GitHub | Forge::Forgejo, status::UNPROCESSABLE)
        | (Forge::GitLab | Forge::Forgejo, status::BAD_REQUEST) => Kind::Conflict,
        (_, status::NOT_FOUND) => Kind::Missing,
        _ => return checked(forge, response),
    };
    Err(Error::answered(kind, response.status, said(response)))
}

/// `body` read as `T`, each struct from an object alone: serde would read
/// one from an array as well, item by item, where the TypeScript package
/// asks for an object.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is not, of the member that did not read.
pub(crate) fn json<T: DeserializeOwned>(body: &[u8]) -> Result<T, Error> {
    strict::from_slice(body).map_err(|unread| Error::malformed(unread.member()))
}

/// A `T` read from an object alone where serde reads it from a value it
/// buffered, as it does for each arm of an untagged enum, which the reader
/// of [`json`] does not reach into.
pub(crate) struct Object<T>(pub(crate) T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(Strict::new(deserializer)).map(Object)
    }
}

/// A number a forge wrote, an issue's, a pull request's or a comment's: a
/// whole number of none or more, and no larger than [`MOST_NUMBER`], so that
/// every language reads it alike.
///
/// # Errors
///
/// Where it is no such number, which the answer it is in is
/// [`Kind::Malformed`] for.
pub(crate) fn number<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let number = u64::deserialize(deserializer)?;
    if number > MOST_NUMBER {
        return Err(D::Error::custom(
            "a number larger than every language reads",
        ));
    }
    Ok(number)
}

/// A text a forge wrote, where it holds something: a forge writes an
/// empty text where it has nothing to say, as GitHub does of a
/// deployment's description, so an empty one reads as none, as a text left
/// out or `null` does. A field read so is `#[serde(default)]`, as one that
/// is left out is none.
pub(crate) fn filled<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<String>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.filter(|text| !text.is_empty()))
}

/// A number a forge wrote that is read as [`number`] reads one, where it is
/// one member of a body among others that may be left out.
#[derive(Clone, Copy, Deserialize)]
pub(crate) struct Counted(#[serde(deserialize_with = "number")] pub(crate) u64);

/// What GitLab writes after the time of day in a webhook's times, which
/// are in UTC: `2026-10-28 21:42:40 UTC`.
#[cfg(feature = "events")]
const GITLAB_UTC: &str = " UTC";

/// The moment `text` writes, as RFC 3339 does, with any offset, or as
/// GitLab writes most of the times in its webhooks, a date and a time of
/// day in UTC parted by a space and followed by ` UTC`, or as an older one
/// writes when a deployment changed, with an offset that has no colon in the
/// place of `UTC`: `2021-04-28 21:50:00 +0200`.
///
/// # Errors
///
/// [`Kind::Malformed`] where it writes none of them.
#[cfg(feature = "events")]
pub(crate) fn hook_at(text: &str) -> Result<Timestamp, Error> {
    if let Some((date, time)) = text
        .strip_suffix(GITLAB_UTC)
        .and_then(|civil| civil.split_once(' '))
    {
        return at(&format!("{date}T{time}Z"));
    }
    let offset = text
        .rsplit_once(' ')
        .and_then(|(civil, offset)| Some((civil.split_once(' ')?, offset.split_at_checked(3)?)));
    match offset {
        Some(((date, time), (hours, minutes))) if minutes.len() == 2 => {
            at(&format!("{date}T{time}{hours}:{minutes}"))
        }
        _ => at(text),
    }
}

/// The moment `text` writes as [`hook_at`] reads one, where it writes one.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is there and writes none.
#[cfg(feature = "events")]
pub(crate) fn hook_at_any(text: Option<&str>) -> Result<Option<Timestamp>, Error> {
    text.map(hook_at).transpose()
}

/// The moment `text` writes, as RFC 3339 does, with any offset.
///
/// # Errors
///
/// [`Kind::Malformed`] where it writes none.
pub(crate) fn at(text: &str) -> Result<Timestamp, Error> {
    text.parse().map_err(|_| Error::new(Kind::Malformed))
}

/// The moment `text` writes, where it writes one.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is there and writes none.
pub(crate) fn at_any(text: Option<&str>) -> Result<Option<Timestamp>, Error> {
    text.map(at).transpose()
}

/// What an error body says, by the shapes the three forges write it in.
#[derive(Deserialize)]
struct Said {
    message: Option<Value>,
    error: Option<Value>,
}

/// What `response`'s body says of the refusal, where it says anything: its
/// `message`, or else its `error`, as GitLab names an OAuth refusal; a
/// message that is not a text, such as GitLab's fields and what is wrong
/// with each, written as its JSON. At most [`MOST_SAID`] characters of it
/// are kept, withheld before they are cut.
pub(crate) fn said(response: &Response) -> Option<Quoted> {
    let said: Said = strict::from_slice(response.body.as_deref()?).ok()?;
    let value = said.message.or(said.error)?;
    let text = match value {
        Value::String(text) => text,
        other => other.to_string(),
    };
    kept(&text)
}

/// At most [`MOST_SAID`] characters of `text`, withheld before they are
/// cut, where it says anything.
pub(crate) fn kept(text: &str) -> Option<Quoted> {
    let excerpt = Quoted::excerpt(text, MOST_SAID);
    (!excerpt.as_str().trim().is_empty()).then_some(excerpt)
}

/// A refusal the forge wrote in a body it answered beside `status`, a
/// success's, saying `text`: [`Kind::Declined`], what it said kept as a
/// refusal's is.
pub(crate) fn declined(status: u16, text: &str) -> Error {
    Error::answered(Kind::Declined, status, kept(text))
}

/// The rate limit reached, which the forge wrote in a body it answered
/// beside `response`'s status, a success's, saying `text`:
/// [`Kind::RateLimited`], what it said kept as a refusal's is, with how
/// long until the limit resets where the forge said, by its `Retry-After`
/// or else its reset.
pub(crate) fn limited_in_body(response: &Response, text: &str) -> Error {
    Error::answered(Kind::RateLimited, response.status, kept(text))
        .waiting(response.rate_limit_wait())
}

/// What GitHub's message says where a rate limit was exceeded, in lower
/// case.
const LIMIT_TOLD: &str = "rate limit";

/// Whether `said`, what `forge` said of a refusal, says that a rate limit
/// was exceeded: on GitHub alone, whose messages of its primary and
/// secondary limits do, in any case.
pub(crate) fn tells_limit(forge: Forge, said: &str) -> bool {
    forge == Forge::GitHub && said.to_ascii_lowercase().contains(LIMIT_TOLD)
}

/// Whether `response` says the forge's rate limit was reached: a `429` on
/// every forge, and a `403` asking to retry after a while, saying no
/// request is left, or on GitHub saying in its message that a rate limit
/// was exceeded, as GitHub, GitHub Enterprise Server and GHE.com send their
/// primary and secondary limits. A `403` that says none of these is a token
/// without the permission.
fn limited(forge: Forge, response: &Response, said: Option<&str>) -> bool {
    let told =
        response.status == status::FORBIDDEN && said.is_some_and(|said| tells_limit(forge, said));
    response.rate_limited() || told
}

/// The refusal `response` is, which did not succeed: the rate limit
/// reached, with how long until it resets where the forge said, by its
/// `Retry-After` or else its reset; a token missing or refused; one without
/// the permission; or any other status. Each keeps what the forge said.
pub(crate) fn refused(forge: Forge, response: &Response) -> Error {
    let said = said(response);
    if limited(forge, response, said.as_ref().map(Quoted::as_str)) {
        return Error::answered(Kind::RateLimited, response.status, said)
            .waiting(response.rate_limit_wait());
    }
    let kind = match response.status {
        status::UNAUTHORIZED => Kind::Unauthorized,
        status::FORBIDDEN => Kind::Forbidden,
        _ => Kind::Answered,
    };
    Error::answered(kind, response.status, said)
}

/// An error of `kind`, of the status `response` answered, with what the
/// forge said of it.
pub(crate) fn reasoned(kind: Kind, forge: Forge, response: &Response) -> Error {
    let said = refused(forge, response).said().cloned();
    Error::answered(kind, response.status, said)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_testkit::exchange::response;

    use super::*;

    #[test]
    fn a_success_is_read_whole() {
        let ok = response(200, &[], "[]");
        assert_eq!(checked(Forge::GitHub, &ok).unwrap(), b"[]");
        let cut = response(200, &[], "[]").within(1);
        let refused = checked(Forge::GitHub, &cut).unwrap_err();
        assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(1)));
        assert_eq!(json::<Vec<u8>>(b"[1]").unwrap(), [1]);
        assert_eq!(json::<Vec<u8>>(b"{").unwrap_err().reason(), Kind::Malformed);
    }

    #[derive(Debug, Deserialize, PartialEq)]
    struct Named {
        name: String,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Named(Object<Named>),
        Other(serde::de::IgnoredAny),
    }

    #[test]
    fn a_struct_is_read_from_an_object_alone() {
        assert_eq!(json::<Named>(br#"{"name":"a"}"#).unwrap().name, "a");
        assert_eq!(
            json::<Named>(br#"["a"]"#).unwrap_err().reason(),
            Kind::Malformed
        );
        assert_eq!(
            json::<Vec<Named>>(br#"[["a"]]"#).unwrap_err().reason(),
            Kind::Malformed
        );
        let detail = |body: &str| json::<Vec<Named>>(body.as_bytes()).unwrap_err().detail();
        assert_eq!(
            detail(r#"[{"name":"a"},{"name":["s3cret"]}]"#),
            Some("name")
        );
        assert_eq!(detail("[7]"), None);
        // An untagged enum buffers what it reads, and its arm reads that
        // from an object alone too.
        let read = |body: &[u8]| matches!(json::<Either>(body), Ok(Either::Named(Object(_))));
        assert!(read(br#"{"name":"a"}"#));
        assert!(!read(br#"["a"]"#));
        let said = |body: &str| {
            refused(Forge::GitHub, &response(400, &[], body))
                .said()
                .map(ToString::to_string)
        };
        assert_eq!(said(r#"{"message":"no"}"#).as_deref(), Some("no"));
        assert_eq!(said(r#"["no", null]"#), None);
    }

    #[test]
    fn a_write_s_conflict_is_told_by_each_forge_s_statuses() {
        let cases = [
            (Forge::GitHub, 409, Kind::Conflict),
            (Forge::GitLab, 409, Kind::Conflict),
            (Forge::Forgejo, 412, Kind::Conflict),
            (Forge::GitHub, 422, Kind::Conflict),
            (Forge::Forgejo, 422, Kind::Conflict),
            (Forge::GitLab, 422, Kind::Answered),
            (Forge::GitLab, 400, Kind::Conflict),
            (Forge::Forgejo, 400, Kind::Conflict),
            (Forge::GitHub, 400, Kind::Answered),
            (Forge::GitLab, 404, Kind::Missing),
            (Forge::GitHub, 403, Kind::Forbidden),
            (Forge::GitHub, 429, Kind::RateLimited),
        ];
        for (forge, status, kind) in cases {
            let body = r#"{"message":"is at 1a2b but expected 3c4d"}"#;
            let error = written(forge, &response(status, &[], body)).unwrap_err();
            assert_eq!(error.reason(), kind, "{forge:?} {status}");
            assert_eq!(error.status(), Some(status));
            assert_eq!(
                error.said().map(Quoted::as_str),
                Some("is at 1a2b but expected 3c4d")
            );
        }
        assert_eq!(
            written(Forge::GitLab, &response(201, &[], "{}")).unwrap(),
            b"{}"
        );
    }

    #[test]
    fn a_time_is_read_with_any_offset() {
        assert_eq!(
            at("2026-01-02T03:04:05+01:00").unwrap().to_string(),
            "2026-01-02T02:04:05Z"
        );
        assert_eq!(
            at("2026-01-02T03:04:05.081Z").unwrap().to_string(),
            "2026-01-02T03:04:05.081Z"
        );
        assert_eq!(at("yesterday").unwrap_err().reason(), Kind::Malformed);
        assert_eq!(at_any(None).unwrap(), None);
        assert!(at_any(Some("2026-01-01T00:00:00Z")).unwrap().is_some());
    }

    #[cfg(feature = "events")]
    #[test]
    fn a_webhook_time_is_read_as_each_forge_writes_it() {
        assert_eq!(
            hook_at("2026-10-28 21:42:40 UTC").unwrap().to_string(),
            "2026-10-28T21:42:40Z"
        );
        assert_eq!(
            hook_at("2011-12-12T14:27:31+02:00").unwrap().to_string(),
            "2011-12-12T12:27:31Z"
        );
        assert_eq!(
            hook_at("2021-04-28 21:50:00 +0200").unwrap().to_string(),
            "2021-04-28T19:50:00Z"
        );
        for written in [
            "2026-10-28T21:42:40Z UTC",
            "2026-10-28 21:42:40 +02:00 UTC",
            "2026-10-28 21:42:40 +02:00",
            "2026-10-28 21:42:40 +020",
            "2026-10-28 21:42:40 0200",
            "2026-10-28 +0200",
            "2026-10-28 21:42:40 +0200[Europe/Paris]",
            " UTC",
        ] {
            assert_eq!(hook_at(written).unwrap_err().reason(), Kind::Malformed);
        }
        assert_eq!(hook_at_any(None).unwrap(), None);
        assert!(
            hook_at_any(Some("2026-01-01 00:00:00 UTC"))
                .unwrap()
                .is_some()
        );
    }

    #[test]
    fn a_rate_limit_is_told_from_a_refused_token() {
        type Case<'a> = (Forge, u16, &'a [(&'a str, &'a str)], &'a str, Kind);
        let cases: [Case<'_>; 9] = [
            (Forge::GitLab, 429, &[], "", Kind::RateLimited),
            (Forge::Forgejo, 429, &[], "", Kind::RateLimited),
            (
                Forge::GitHub,
                403,
                &[("x-ratelimit-remaining", "0")],
                "",
                Kind::RateLimited,
            ),
            (
                Forge::GitLab,
                403,
                &[("retry-after", "30")],
                "",
                Kind::RateLimited,
            ),
            (
                Forge::GitHub,
                403,
                &[],
                r#"{"message":"You have exceeded a secondary rate limit."}"#,
                Kind::RateLimited,
            ),
            (
                Forge::GitLab,
                403,
                &[],
                r#"{"message":"Rate limit exceeded"}"#,
                Kind::Forbidden,
            ),
            (
                Forge::GitHub,
                403,
                &[("x-ratelimit-remaining", "12")],
                "",
                Kind::Forbidden,
            ),
            (
                Forge::GitHub,
                401,
                &[],
                r#"{"message":"Bad credentials"}"#,
                Kind::Unauthorized,
            ),
            (Forge::GitHub, 500, &[], "", Kind::Answered),
        ];
        for (forge, status, headers, body, kind) in cases {
            let error = checked(forge, &response(status, headers, body)).unwrap_err();
            assert_eq!(error.reason(), kind, "{status} {body}");
            assert_eq!(error.status(), Some(status));
        }
    }

    #[test]
    fn a_rate_limit_says_when_it_resets() {
        let error = refused(Forge::GitLab, &response(429, &[("retry-after", "30")], ""));
        assert_eq!(error.retry_after(), Some(Duration::from_secs(30)));
        let error = refused(
            Forge::GitHub,
            &response(
                403,
                &[
                    ("x-ratelimit-remaining", "0"),
                    ("x-ratelimit-reset", "1767225660"),
                    ("date", "Thu, 01 Jan 2026 00:00:00 GMT"),
                ],
                "",
            ),
        );
        assert_eq!(error.retry_after(), Some(Duration::from_secs(60)));
        assert_eq!(
            refused(Forge::Forgejo, &response(429, &[], "")).retry_after(),
            None
        );
    }

    #[test]
    fn what_the_forge_said_is_kept_short_and_withheld() {
        let said = |body: &str| {
            refused(Forge::GitHub, &response(422, &[], body))
                .said()
                .map(ToString::to_string)
        };
        assert_eq!(
            said(r#"{"message":"Validation Failed","errors":[]}"#).as_deref(),
            Some("Validation Failed")
        );
        assert_eq!(
            said(r#"{"message":{"title":["can't be blank"]}}"#).as_deref(),
            Some(r#"{"title":["can't be blank"]}"#)
        );
        assert_eq!(
            said(r#"{"error":"insufficient_scope"}"#).as_deref(),
            Some("insufficient_scope")
        );
        assert_eq!(
            said(r#"{"message":null,"error":"x"}"#).as_deref(),
            Some("x")
        );
        assert_eq!(said(r#"{"message":"  "}"#), None);
        assert_eq!(said(r#"{"other":1}"#), None);
        assert_eq!(said("not json"), None);
        assert_eq!(
            refused(Forge::GitHub, &response(500, &[], "").within(0)).said(),
            None
        );
        let long = format!(r#"{{"message":"{}"}}"#, "é".repeat(MOST_SAID + 5));
        assert_eq!(
            said(&long).map(|said| said.chars().count()),
            Some(MOST_SAID)
        );
        let leaked = said(r#"{"message":"bad token: password=hunter2"}"#).unwrap();
        assert!(!leaked.contains("hunter2"), "{leaked}");
        // A URL's password is known by the `@` after it, which the cut takes
        // away: it is withheld before the cut.
        let password = "x".repeat(MOST_SAID);
        let cut = said(&format!(
            r#"{{"message":"refused https://ana:{password}@host.example"}}"#
        ))
        .unwrap();
        assert_eq!(cut, "refused https://[REDACTED]@host.example");
    }
}

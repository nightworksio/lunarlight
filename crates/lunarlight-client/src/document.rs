//! A problem read back: what an RFC 9457 document says.

use std::fmt;

use lunarlight_json::strict::{self, Mark};
use serde_json::{Map, Value};

/// The most bytes a problem is read from. One that is longer is no document
/// a person or a program is told something by.
const MOST_BYTES: usize = 64 * 1024;

/// The most places of a body a problem is read with.
const MOST_PLACES: usize = 1000;

/// What the service said of a request it refused: an RFC 9457 document, as
/// it was read.
///
/// `lunarlight_problem::Problem` is one an application writes, whose code it
/// declares. This is the other end: each member is what the service wrote, or
/// nothing where it wrote none, or one of another type.
///
/// Its texts are the application's own, for its own page. Its `Debug` holds
/// what tells one from another, its status, its code and its kind, and no
/// text that may quote what a person wrote.
#[derive(Clone, PartialEq, Eq)]
pub struct Problem {
    members: Map<String, Value>,
}

impl Problem {
    /// The problem `body` holds, where it is a document of one: read by
    /// `json`'s reader of a stranger's text, so a member written twice, at
    /// any depth, makes it none. Of two `type` members another reader may
    /// keep the first, and tell the person another problem.
    pub(crate) fn read(body: &[u8]) -> Option<Self> {
        if body.len() > MOST_BYTES {
            return None;
        }
        let within = lunarlight_json::Limits::new().bytes(MOST_BYTES);
        let members =
            strict::unique(std::str::from_utf8(body).ok()?, within, Mark::Refused).ok()?;
        Some(Self { members })
    }

    /// The text of the member `name`, where it holds one.
    fn text(&self, name: &str) -> Option<&str> {
        self.members.get(name)?.as_str()
    }

    /// What kind of problem it is, as a URI: `about:blank` where it says
    /// none, as RFC 9457 has it.
    #[must_use]
    pub fn type_uri(&self) -> &str {
        self.text("type").unwrap_or("about:blank")
    }

    /// Its title, a few words that are the same for each of its type.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.text("title")
    }

    /// What went wrong this time.
    #[must_use]
    pub fn detail(&self) -> Option<&str> {
        self.text("detail")
    }

    /// Its code in the application's list of them, such as `NOTES-4`.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        self.text("code")
    }

    /// The kind of refusal it is, in `snake_case`, where the application
    /// names no code for it: `session_idle`, say.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.text("kind")
    }

    /// What to do about it.
    #[must_use]
    pub fn todo(&self) -> Option<&str> {
        self.text("todo")
    }

    /// Whether its code or its kind is `name`.
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        self.code() == Some(name) || self.kind() == Some(name)
    }

    /// Each place of the request's body that is off its type or breaks a
    /// rule, in the order the service names them, for a form to show each
    /// beside its field; none where it names none.
    #[must_use]
    pub fn places(&self) -> Vec<Place<'_>> {
        let places = self.members.get("errors").and_then(Value::as_array);
        let places = places.into_iter().flatten().take(MOST_PLACES);
        places
            .filter_map(|place| {
                Some(Place {
                    pointer: place.get("pointer")?.as_str()?,
                    reason: place.get("reason")?.as_str()?,
                })
            })
            .collect()
    }

    /// Whether the body is off at more places than are named.
    #[must_use]
    pub fn places_cut(&self) -> bool {
        self.members.get("errors_cut") == Some(&Value::Bool(true))
    }

    /// The member `name`, whatever it holds: one the application adds.
    #[must_use]
    pub fn member(&self, name: &str) -> Option<&Value> {
        self.members.get(name)
    }
}

impl fmt::Debug for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Problem")
            .field("code", &self.code())
            .field("kind", &self.kind())
            .finish_non_exhaustive()
    }
}

/// One place of a request's body a [`Problem`] names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place<'p> {
    pointer: &'p str,
    reason: &'p str,
}

impl<'p> Place<'p> {
    /// The JSON Pointer of it in the body, `/text`.
    #[must_use]
    pub const fn pointer(&self) -> &'p str {
        self.pointer
    }

    /// What it does not meet: the keyword of the type's schema, `maxLength`,
    /// or the kind of the application's rule.
    #[must_use]
    pub const fn reason(&self) -> &'p str {
        self.reason
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(document: &Value) -> Problem {
        Problem::read(document.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn each_member_is_read_as_the_service_wrote_it() {
        let problem = read(&json!({
            "type": "https://notes.example/errors/4",
            "title": "Taken",
            "status": 409,
            "detail": "the name `s3cret` is taken",
            "code": "NOTES-4",
            "kind": "taken",
            "todo": "Choose another name.",
            "until": 7,
        }));
        assert_eq!(problem.type_uri(), "https://notes.example/errors/4");
        assert_eq!(problem.title(), Some("Taken"));
        assert_eq!(problem.detail(), Some("the name `s3cret` is taken"));
        assert_eq!(problem.code(), Some("NOTES-4"));
        assert_eq!(problem.kind(), Some("taken"));
        assert_eq!(problem.todo(), Some("Choose another name."));
        assert_eq!(problem.member("until"), Some(&json!(7)));
        assert_eq!(problem.member("else"), None);
        assert!(problem.is("NOTES-4") && problem.is("taken") && !problem.is("Taken"));
        assert_eq!(
            format!("{problem:?}"),
            r#"Problem { code: Some("NOTES-4"), kind: Some("taken"), .. }"#
        );
    }

    #[test]
    fn a_member_that_is_missing_or_of_another_type_is_none() {
        for document in [
            json!({}),
            json!({ "type": 1, "title": 2, "code": [], "kind": null }),
        ] {
            let problem = read(&document);
            assert_eq!(problem.type_uri(), "about:blank");
            assert_eq!((problem.title(), problem.code()), (None, None));
            assert_eq!((problem.kind(), problem.detail()), (None, None));
            assert_eq!(problem.places(), []);
            assert!(!problem.places_cut());
        }
    }

    #[test]
    fn the_places_of_a_body_are_read_in_order_and_one_that_is_none_is_passed_over() {
        let place = |pointer, reason| Place { pointer, reason };
        let problem = read(&json!({
            "errors": [
                { "pointer": "/text", "reason": "maxLength" },
                { "pointer": "/at" },
                { "reason": "type" },
                7,
                { "pointer": "", "reason": "no_night" },
            ],
            "errors_cut": true,
        }));
        let places = problem.places();
        assert_eq!(places, [place("/text", "maxLength"), place("", "no_night")]);
        assert_eq!(
            (places[0].pointer(), places[0].reason()),
            ("/text", "maxLength")
        );
        assert!(problem.places_cut());
        assert!(!read(&json!({ "errors_cut": false })).places_cut());
        let many = vec![json!({ "pointer": "", "reason": "type" }); 1001];
        assert_eq!(read(&json!({ "errors": many })).places().len(), 1000);
    }

    #[test]
    fn what_is_no_object_or_too_long_is_no_problem() {
        for body in ["", "[]", "7", "{", "\"a\""] {
            assert_eq!(Problem::read(body.as_bytes()), None, "{body}");
        }
        // A member written twice, at any depth and however escaped, makes
        // it none: another reader may keep the other of the two.
        for body in [
            r#"{"type":"https://a.example/x","type":"https://a.example/y"}"#,
            r#"{"type":"https://a.example/x","\u0074ype":"https://a.example/y"}"#,
            r#"{"errors":[{"pointer":"/a","pointer":"/b"}]}"#,
        ] {
            assert_eq!(Problem::read(body.as_bytes()), None, "{body}");
        }
        assert_eq!(Problem::read(b"{\"title\":\"\xff\"}"), None);
        let long = |bytes: usize| format!("{{}}{}", " ".repeat(bytes.saturating_sub(2)));
        assert!(Problem::read(long(64 * 1024).as_bytes()).is_some());
        assert_eq!(Problem::read(long(64 * 1024 + 1).as_bytes()), None);
    }
}

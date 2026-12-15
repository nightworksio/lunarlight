//! A document fetched by its id, as a request, and the server's answer
//! read.
//!
//! The request reaches whatever host the id names, which a stranger chose,
//! so send it through a client that reaches only public addresses, such as
//! `lunarlight-egress`'s.

use lunarlight_http::{Method, Request, Response, TooLong};
use lunarlight_secret::SecretText;

use crate::error::{Error, Kind};
use crate::id::document_of;
use crate::media::{ACTIVITY_JSON, is_activity_json};
use crate::read::Rules;

/// The request for the document `id` names: a `GET` of the id without its
/// fragment, asking for `ActivityPub` JSON, saying it is sent by `agent`, and
/// reading no more of the answer than `rules` read of a document.
///
/// # Errors
///
/// [`Kind::BadId`] where `id` is no id the rules take.
pub fn fetch(id: &str, rules: &Rules, agent: &str) -> Result<Request, Error> {
    rules.ids.origin(id).ok_or(Kind::BadId)?;
    Ok(
        Request::new(Method::Get, SecretText::plain(document_of(id)))
            .accepting(ACTIVITY_JSON)
            .identified(agent)
            .at_most(rules.limits.most_bytes()),
    )
}

/// The body of `response`, the answer to a [`fetch`], where it is a
/// document.
///
/// # Errors
///
/// [`Kind::Status`] where the server did not answer with a success,
/// [`Kind::NotActivityJson`] where it answered another media type, and
/// [`Kind::TooLarge`] where the body was longer than was read, naming the
/// limit that held. Its
/// `Content-Type` is read as `rules` say.
pub fn answered<'r>(response: &'r Response, rules: &Rules) -> Result<&'r [u8], Error> {
    if !response.succeeded() {
        return Err(Error::answered(response.status));
    }
    let content_type = response
        .headers
        .get("content-type")
        .map(|value| value.expose().to_string());
    if !is_activity_json(content_type.as_deref(), rules.media) {
        return Err(Kind::NotActivityJson.into());
    }
    response
        .body
        .as_deref()
        .ok_or_else(|| TooLong::new(response.most).into())
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Headers;

    use super::*;

    const KEY: &str = "https://social.example/users/ana#main-key";

    #[test]
    fn a_document_is_fetched_by_its_id_as_activity_json_on_https_alone() {
        for refused in [
            "https://social.example/users/%2e%2e/ana#main-key",
            "http://social.example/users/ana#main-key",
            "https://ana@social.example/users/ana#main-key",
            "https:///users/ana",
            "social.example/users/ana",
        ] {
            assert_eq!(
                fetch(refused, &Rules::new(), "agent").map_err(|e| e.kind()),
                Err("bad_id"),
                "{refused}"
            );
        }
        let request = fetch(KEY, &Rules::new(), "tester/1.0").unwrap();
        assert_eq!(
            request.url.expose().as_str(),
            "https://social.example/users/ana"
        );
        assert_eq!(request.method, Method::Get);
        let header = |name: &str| {
            request
                .headers
                .get(name)
                .map(|value| value.expose().to_string())
        };
        assert_eq!(header("accept").as_deref(), Some(ACTIVITY_JSON));
        assert_eq!(header("user-agent").as_deref(), Some("tester/1.0"));
        assert_eq!(request.most, Some(262_144));
    }

    #[test]
    fn an_answer_is_a_document_when_it_succeeds_as_activity_json_whole() {
        let typed = |kind: &str| Headers::received([("Content-Type", kind)]);
        let ok = Response::new(200, typed("application/activity+json"), "{}");
        assert_eq!(answered(&ok, &Rules::new()), Ok(&b"{}"[..]));
        let gone = Response::new(410, typed("application/activity+json"), "");
        let error = answered(&gone, &Rules::new()).unwrap_err();
        assert_eq!((error.kind(), error.status()), ("status", Some(410)));
        let page = Response::new(200, typed("text/html"), "<html>");
        assert_eq!(
            answered(&page, &Rules::new()).map_err(|e| e.kind()),
            Err("not_activity_json")
        );
        let untyped = Response::new(200, Headers::new(), "{}");
        assert_eq!(
            answered(&untyped, &Rules::new()).map_err(|e| e.kind()),
            Err("not_activity_json")
        );
        let long = Response::new(200, typed("application/activity+json"), "{}").within(1);
        let error = answered(&long, &Rules::new()).unwrap_err();
        assert_eq!((error.kind(), error.most()), ("too_large", Some(1)));
        assert_eq!(
            error.to_string(),
            "the document is longer than is read, which is 1 byte"
        );
        // A document read within no limit names none.
        let unbound = Response {
            body: None,
            ..Response::new(200, typed("application/activity+json"), "{}")
        };
        let error = answered(&unbound, &Rules::new()).unwrap_err();
        assert_eq!((error.kind(), error.most()), ("too_large", None));
        assert_eq!(error.to_string(), "the document is longer than is read");
        assert_eq!(Error::from(Kind::TooLarge).most(), None);
        let unquoted = Response::new(
            200,
            typed("application/ld+json; profile=https://www.w3.org/ns/activitystreams"),
            "{}",
        );
        assert!(answered(&unquoted, &Rules::new()).is_err());
        let lenient = Rules {
            media: lunarlight_http::MediaReading::Lenient,
            ..Rules::new()
        };
        assert_eq!(answered(&unquoted, &lenient), Ok(&b"{}"[..]));
    }
}

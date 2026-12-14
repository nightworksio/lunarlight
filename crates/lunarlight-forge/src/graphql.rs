//! What a forge offers through its GraphQL API alone: GitHub's merge
//! queue, and GitLab's vulnerabilities, whose REST listing GitLab
//! deprecated. A query is a request and an answer as a REST call is, sent
//! with the same headers and token.

use lunarlight_http::base::graphql_endpoint;
use lunarlight_http::{Method, Request, Response, media};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::answer::{checked, declined, json};
use crate::api::{Api, Forge};
use crate::error::Error;

/// The endpoint beside `api`'s REST API, as `lunarlight_http` writes one
/// where the API's version would be: a GitHub Enterprise Server's
/// `https://ghe.example/api/v3` answers GraphQL at
/// `https://ghe.example/api/graphql`, and api.github.com and a GHE.com
/// tenant's `https://api.acme.ghe.com` at `/graphql`; a GitLab's
/// `https://git.example/api/v4` at `https://git.example/api/graphql`.
pub(crate) fn endpoint(api: &Api) -> String {
    let version = match api.forge() {
        Forge::GitLab => "v4",
        Forge::GitHub | Forge::Forgejo => "v3",
    };
    graphql_endpoint(api.base(), version)
}

/// The request asking `api`'s GraphQL endpoint `query` with `variables`.
pub(crate) fn request(api: &Api, query: &str, variables: &Value) -> Request {
    api.request(Method::Post, endpoint(api))
        .header("Content-Type", SecretText::plain(media::JSON))
        .body(json!({ "query": query, "variables": variables }).to_string())
}

/// An answer of a GraphQL API: its data, and the errors it lists.
#[derive(Deserialize)]
struct Envelope<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<Value>,
}

/// The data `forge` answered, where it listed no error: none where it
/// says nothing.
///
/// # Errors
///
/// As [`checked`] says; [`Kind::Malformed`](crate::Kind::Malformed) where
/// the body is not a GraphQL answer of `T`; and
/// [`Kind::Declined`](crate::Kind::Declined) where it lists errors, saying
/// the message of each, as its text, or as its JSON where it is not one,
/// joined by `; `.
pub(crate) fn data<T: DeserializeOwned>(
    forge: Forge,
    response: &Response,
) -> Result<Option<T>, Error> {
    let envelope: Envelope<T> = json(checked(forge, response)?)?;
    if envelope.errors.is_empty() {
        return Ok(envelope.data);
    }
    let said: Vec<String> = envelope
        .errors
        .iter()
        .filter_map(|error| error.get("message"))
        .map(|message| match message {
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
        .collect();
    Err(declined(response.status, &said.join("; ")))
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::exchange::response;

    use super::*;
    use crate::error::Kind;

    #[test]
    fn graphql_is_asked_beside_each_kind_of_rest_api() {
        for (forge, rest, graphql) in [
            (
                Forge::GitHub,
                "https://api.github.com",
                "https://api.github.com/graphql",
            ),
            (
                Forge::GitHub,
                "https://api.acme.ghe.com/",
                "https://api.acme.ghe.com/graphql",
            ),
            (
                Forge::GitHub,
                "https://ghe.example/api/v3",
                "https://ghe.example/api/graphql",
            ),
            (
                Forge::GitLab,
                "https://gitlab.com/api/v4",
                "https://gitlab.com/api/graphql",
            ),
            (
                Forge::GitLab,
                "https://git.example/gitlab/api/v4/",
                "https://git.example/gitlab/api/graphql",
            ),
            (
                Forge::GitLab,
                "https://git.example/api/v3",
                "https://git.example/api/v3/graphql",
            ),
        ] {
            let api = Api::at(forge, rest).unwrap();
            assert_eq!(endpoint(&api), graphql, "{rest}");
        }
        let asked = request(
            &Api::github(),
            "query { viewer { login } }",
            &json!({"a": 1}),
        );
        assert_eq!(asked.method, Method::Post);
        let body: Value = serde_json::from_slice(&asked.body).unwrap();
        assert_eq!(
            body,
            json!({"query": "query { viewer { login } }", "variables": {"a": 1}})
        );
        let typed = asked.headers.get("content-type").unwrap();
        assert_eq!(typed.expose().as_str(), "application/json");
    }

    #[derive(Debug, Deserialize, PartialEq)]
    struct Viewer {
        login: String,
    }

    #[test]
    fn errors_beside_a_success_are_declined_with_what_they_say() {
        let read = |body: &str| data::<Viewer>(Forge::GitHub, &response(200, &[], body));
        assert_eq!(
            read(r#"{"data": {"login": "octo"}}"#).unwrap(),
            Some(Viewer {
                login: "octo".to_owned()
            })
        );
        assert_eq!(read(r#"{"data": null}"#).unwrap(), None);
        assert_eq!(read("{}").unwrap(), None);
        let error = read(
            r#"{"data": null, "errors": [{"message": "Pull request is not mergeable"}, {"type": "X"}, {"message": {"a": 1}}]}"#,
        )
        .unwrap_err();
        assert_eq!(error.reason(), Kind::Declined);
        assert_eq!(error.status(), Some(200));
        assert_eq!(
            error.said().map(ToString::to_string).as_deref(),
            Some(r#"Pull request is not mergeable; {"a":1}"#)
        );
        let unsaid = read(r#"{"errors": [{"type": "X"}]}"#).unwrap_err();
        assert_eq!((unsaid.reason(), unsaid.said()), (Kind::Declined, None));
        assert_eq!(read("[]").unwrap_err().reason(), Kind::Malformed);
        let refused = data::<Viewer>(Forge::GitHub, &response(401, &[], "{}")).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unauthorized);
    }
}

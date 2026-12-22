//! What a forge is asked through its GraphQL API: GitHub's merge queue,
//! which its GraphQL API alone takes, GitLab's vulnerabilities, whose REST
//! listing GitLab deprecated, and an owner's repositories, each page of
//! them in one query. A query is a request and an answer as a REST call is,
//! sent with the same headers and token, and a connection is read a page at
//! a time by the cursor each page ends at.

use lunarlight_http::base::graphql_endpoint;
use lunarlight_http::{Method, Request, Response, media};
use lunarlight_secret::SecretText;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::answer::{checked, declined, json, limited_in_body, tells_limit};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::list::{Graphed, Weighed};
use crate::repository::MOST_NUMBER;

/// The type of the error GitHub's GraphQL API lists where its rate limit
/// refused a query, which it answers with `200`.
pub const GRAPHQL_RATE_LIMITED: &str = "RATE_LIMITED";

/// Where a GraphQL answer's body says [`GRAPHQL_RATE_LIMITED`]: the `type`
/// of an error among those it lists. It is a path of keys as a hint of
/// `lunarlight-pace` takes one, so a caller that paces its requests is
/// told of the refusal by the same words this crate reads it by:
/// `Hint::rate_limited(GRAPHQL_RATE_LIMITED_AT, GRAPHQL_RATE_LIMITED)`.
pub const GRAPHQL_RATE_LIMITED_AT: [&str; 2] = ["errors", "type"];

/// The endpoint beside `api`'s REST API, as `lunarlight_http` writes one
/// where the API's version would be: a GitHub Enterprise Server's
/// `https://ghe.example/api/v3` answers GraphQL at
/// `https://ghe.example/api/graphql`, and api.github.com and a GHE.com
/// tenant's `https://api.acme.ghe.com` at `/graphql`; a GitLab's
/// `https://git.example/api/v4` at `https://git.example/api/graphql`. One
/// the caller put elsewhere, through [`Api::graphql_at`], is where it put
/// it.
pub(crate) fn endpoint(api: &Api) -> String {
    if let Some(endpoint) = api.graphql_endpoint() {
        return endpoint.to_owned();
    }
    let version = match api.forge() {
        Forge::GitLab => "v4",
        Forge::GitHub | Forge::Forgejo => "v3",
    };
    graphql_endpoint(api.base(), version)
}

/// The request asking `api`'s GraphQL endpoint `query` with `variables`.
pub(crate) fn request(api: &Api, query: &str, variables: &Value) -> Request {
    posted(api).body(json!({ "query": query, "variables": variables }).to_string())
}

/// The request asking `api`'s GraphQL endpoint the mutation `query` with
/// `variables` that hold what a file holds: shown by its length alone
/// where bodies are shown, since a file may hold anything, a credential
/// among it.
pub(crate) fn sealed(api: &Api, query: &str, variables: &Value) -> Request {
    posted(api).sealed_body(json!({ "query": query, "variables": variables }).to_string())
}

/// A request to `api`'s GraphQL endpoint, of JSON, with no body yet.
fn posted(api: &Api) -> Request {
    api.request(Method::Post, endpoint(api))
        .header("Content-Type", SecretText::plain(media::JSON))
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
/// As [`checked`] says; [`Kind::Malformed`] where the body is not a GraphQL
/// answer of `T`; [`Kind::RateLimited`] where it lists errors that are the
/// rate limit's, as [`limited`] tells, with how long until it resets where
/// the forge said; and [`Kind::Declined`] where it lists any other errors.
/// Each says the message of every error, as its text, or as its JSON where
/// it is not one, joined by `; `.
pub(crate) fn data<T: DeserializeOwned>(
    forge: Forge,
    response: &Response,
) -> Result<Option<T>, Error> {
    answered(forge, response, Gone::Refused)
}

/// The data a query of one thing answered, as [`data`] reads it: none
/// where the forge says the thing the query asks of is not there, as
/// GitHub answers a `repository` it has no such one of, or shows none of
/// to the token, with `null` and an error of the type `NOT_FOUND` at that
/// field. A listing reads that as it reads a repository answered `null`:
/// nothing on its first page, and gone on a later one.
///
/// # Errors
///
/// As [`data`] says, where any error it lists is another, or is at a
/// field below the query's own.
pub(crate) fn found<T: DeserializeOwned>(
    forge: Forge,
    response: &Response,
) -> Result<Option<T>, Error> {
    answered(forge, response, Gone::One)
}

/// The data a query of several things, each under an alias, answered, as
/// [`data`] reads it: where GitHub says one of them is not there, with
/// `null` at its alias and an error of the type `NOT_FOUND` at it, the
/// others are read all the same, and that one is the `null` at its alias.
///
/// # Errors
///
/// As [`data`] says, where any error it lists is another, or is at a
/// field below an alias.
pub(crate) fn aliased<T: DeserializeOwned>(
    forge: Forge,
    response: &Response,
) -> Result<Option<T>, Error> {
    answered(forge, response, Gone::Aliased)
}

/// What an error that says a field the query asks of is not there is
/// taken for: an error as any other, the query's one thing not there, or
/// one of several things under aliases not there, beside the others.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Gone {
    Refused,
    One,
    Aliased,
}

/// The data `forge` answered, as [`data`] reads it, and an error that says
/// a field the query asks of is not there taken as `gone` says.
fn answered<T: DeserializeOwned>(
    forge: Forge,
    response: &Response,
    gone: Gone,
) -> Result<Option<T>, Error> {
    let envelope: Envelope<T> = json(checked(forge, response)?)?;
    if envelope.errors.is_empty() {
        return Ok(envelope.data);
    }
    if gone != Gone::Refused && envelope.errors.iter().all(not_there) {
        return Ok(if gone == Gone::One {
            None
        } else {
            envelope.data
        });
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
    if limited(forge, response, &envelope.errors) {
        return Err(limited_in_body(response, &said.join("; ")));
    }
    Err(declined(response.status, &said.join("; ")))
}

/// The type of the error GitHub's GraphQL API lists where what a field
/// names is not there.
const NOT_FOUND: &str = "NOT_FOUND";

/// Whether `error` says the field the query asks of is not there: of the
/// type [`NOT_FOUND`], at a path of that one field. One at a field below
/// it says a part of the thing is not there, which is no answer of it.
fn not_there(error: &Value) -> bool {
    let path = error.get("path").and_then(Value::as_array);
    text(error, "type") == Some(NOT_FOUND)
        && matches!(path.map(Vec::as_slice), Some([Value::String(_)]))
}

/// Whether `errors`, which `response` lists beside a success's status, are
/// the forge's rate limit refusing the query: one of them is of the type
/// [`GRAPHQL_RATE_LIMITED`], as GitHub writes its primary limit's, or on
/// GitHub says in its message that a rate limit was exceeded, as GitHub
/// writes its secondary limit's; or the answer asks to retry after a
/// while, or says that no request is left, and no error names a kind of
/// its own that is not the rate limit's. GitHub answers a query its limit
/// refused with `200` and these errors, where a REST call is answered
/// `403` or `429`, which [`checked`] reads alike; but the fields say no
/// request is left on any answer, and an error that names its kind, as a
/// field that is not there or a repository the token may not see does,
/// is that error and not the limit, which would wait for nothing.
pub(crate) fn limited(forge: Forge, response: &Response, errors: &[Value]) -> bool {
    let told = errors.iter().any(|error| {
        text(error, "type") == Some(GRAPHQL_RATE_LIMITED)
            || text(error, "message").is_some_and(|message| tells_limit(forge, message))
    });
    let other = errors
        .iter()
        .any(|error| kind(error).is_some_and(|kind| kind != GRAPHQL_RATE_LIMITED));
    let waits = response.retry_after().is_some() || response.rate_limit_remaining() == Some(0);
    told || (waits && !other)
}

/// The kind an error names itself by: its `type`, as GitHub writes one, or
/// else the `code` of its `extensions`, as GraphQL's convention has a
/// server write one and GitHub writes a query it cannot run.
pub(crate) fn kind(error: &Value) -> Option<&str> {
    text(error, "type").or_else(|| {
        error
            .get("extensions")
            .and_then(|extensions| text(extensions, "code"))
    })
}

/// The text an error writes as its `key`, where it writes one.
fn text<'a>(error: &'a Value, key: &str) -> Option<&'a str> {
    error.get(key).and_then(Value::as_str)
}

/// What a GitLab project's global id is written after, its number
/// following.
pub(crate) const GITLAB_PROJECT: &str = "gid://gitlab/Project/";

/// One page of a GraphQL connection, as GitHub and GitLab write one: its
/// nodes, where the next page begins, and how many the connection holds,
/// where the query asks for its `totalCount`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Connection<N> {
    nodes: Vec<N>,
    page_info: PageInfo,
    #[serde(default, deserialize_with = "counted")]
    total_count: Option<u64>,
}

/// A connection's `totalCount`, read as `answer::number` reads one, where
/// it is there and not `null`.
fn counted<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Option<u64>, D::Error> {
    Option::<crate::answer::Counted>::deserialize(deserializer)
        .map(|counted| counted.map(|crate::answer::Counted(total)| total))
}

/// Whether there is a next page, and the cursor it follows.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
    end_cursor: Option<String>,
}

impl<N> Connection<N> {
    /// The page as a listing reads it, each node read by `read`, the
    /// cursor the next page begins after, where the connection says there
    /// is one, and how many it holds, where it says.
    ///
    /// # Errors
    ///
    /// As `read` refuses a node, and [`Kind::Malformed`] where the
    /// connection says there is a next page but names no cursor for it.
    pub(crate) fn graphed<T>(
        self,
        read: impl FnMut(N) -> Result<Weighed<T>, Error>,
    ) -> Result<Graphed<T>, Error> {
        let paged = self.paged()?;
        let weighed = paged
            .nodes
            .into_iter()
            .map(read)
            .collect::<Result<_, _>>()?;
        Ok(Graphed {
            weighed,
            after: paged.after,
            total: paged.total,
        })
    }

    /// Its nodes, the cursor the next page begins after, where it says
    /// there is one, and how many it holds, where it says.
    ///
    /// # Errors
    ///
    /// [`Kind::Malformed`] where it says there is a next page but names no
    /// cursor for it.
    pub(crate) fn paged(self) -> Result<Paged<N>, Error> {
        let info = self.page_info;
        let after = if info.has_next_page {
            Some(info.end_cursor.ok_or_else(|| Error::new(Kind::Malformed))?)
        } else {
            None
        };
        Ok(Paged {
            nodes: self.nodes,
            after,
            total: self.total_count,
        })
    }
}

/// One page of a connection, as [`Connection::paged`] reads it.
pub(crate) struct Paged<N> {
    /// Its nodes, as they were answered.
    pub(crate) nodes: Vec<N>,
    /// The cursor the next page begins after, where there is one.
    pub(crate) after: Option<String>,
    /// How many the connection holds, where the page says.
    pub(crate) total: Option<u64>,
}

/// The number GitLab's global id `id` of a thing of the kind `prefix`
/// names, such as `gid://gitlab/Project/` for a project.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no global id of that kind, or its number
/// is larger than [`MOST_NUMBER`].
pub(crate) fn global_number(id: &str, prefix: &str) -> Result<u64, Error> {
    id.strip_prefix(prefix)
        .filter(|digits| !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|digits| digits.parse::<u64>().ok())
        .filter(|number| *number <= MOST_NUMBER)
        .ok_or_else(|| Error::new(Kind::Malformed))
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

    #[test]
    fn errors_that_are_the_rate_limit_s_are_read_as_it() {
        use std::time::Duration;

        let sent = ("Date", "Sun, 08 Nov 2026 22:00:00 GMT");
        let read = |forge: Forge, headers: &[(&str, &str)], body: &str| {
            data::<Viewer>(forge, &response(200, headers, body)).unwrap_err()
        };
        let primary = r#"{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit already exceeded for user ID 1."}]}"#;
        let limited = read(
            Forge::GitHub,
            &[
                sent,
                ("x-ratelimit-remaining", "0"),
                ("x-ratelimit-reset", "1794175500"),
            ],
            primary,
        );
        assert_eq!(limited.reason(), Kind::RateLimited);
        assert_eq!(limited.status(), Some(200));
        assert_eq!(limited.retry_after(), Some(Duration::from_secs(300)));
        assert_eq!(
            limited.said().map(ToString::to_string).as_deref(),
            Some("API rate limit already exceeded for user ID 1.")
        );
        // The type alone tells it, with no field to say when it resets.
        let bare = read(
            Forge::GitLab,
            &[],
            r#"{"errors": [{"type": "RATE_LIMITED"}]}"#,
        );
        assert_eq!(
            (bare.reason(), bare.retry_after(), bare.said()),
            (Kind::RateLimited, None, None)
        );
        // GitHub's secondary limit says so in its message, in any case.
        let secondary = read(
            Forge::GitHub,
            &[("retry-after", "60")],
            r#"{"errors": [{"message": "You have exceeded a secondary Rate Limit."}]}"#,
        );
        assert_eq!(secondary.reason(), Kind::RateLimited);
        assert_eq!(secondary.retry_after(), Some(Duration::from_secs(60)));
        let worded = r#"{"errors": [{"message": "secondary rate limit"}]}"#;
        assert_eq!(read(Forge::GitHub, &[], worded).reason(), Kind::RateLimited);
        assert_eq!(read(Forge::GitLab, &[], worded).reason(), Kind::Declined);
        // An answer that says no request is left, or to wait, on any forge.
        let other = r#"{"errors": [{"message": "Field 'x' doesn't exist"}]}"#;
        for headers in [
            [("RateLimit-Remaining", "0")],
            [("X-RateLimit-Remaining", "0")],
            [("Retry-After", "1")],
        ] {
            assert_eq!(
                read(Forge::GitLab, &headers, other).reason(),
                Kind::RateLimited
            );
        }
        for headers in [[("RateLimit-Remaining", "3")], [("Retry-After", "soon")]] {
            assert_eq!(
                read(Forge::GitHub, &headers, other).reason(),
                Kind::Declined
            );
        }
        // A type or a message that is not a text tells nothing.
        let typed = r#"{"errors": [{"type": ["RATE_LIMITED"], "message": {"rate limit": 1}}]}"#;
        assert_eq!(read(Forge::GitHub, &[], typed).reason(), Kind::Declined);
        // With no error listed, what the fields say is no refusal.
        let fine = response(
            200,
            &[("x-ratelimit-remaining", "0")],
            r#"{"data": {"login": "a"}}"#,
        );
        assert!(data::<Viewer>(Forge::GitHub, &fine).unwrap().is_some());
        // A refusal by its status is read as any answer's is.
        let refused = response(403, &[("x-ratelimit-remaining", "0")], primary);
        assert_eq!(
            data::<Viewer>(Forge::GitHub, &refused)
                .unwrap_err()
                .reason(),
            Kind::RateLimited
        );
        assert_eq!(GRAPHQL_RATE_LIMITED_AT, ["errors", "type"]);
    }

    #[test]
    fn a_query_of_one_thing_finds_nothing_where_it_is_not_there() {
        let gone = r#"{"data": null, "errors": [{"type": "NOT_FOUND", "path": ["viewer"], "message": "Could not resolve to a User."}]}"#;
        let answer = response(200, &[("x-ratelimit-remaining", "0")], gone);
        assert_eq!(found::<Viewer>(Forge::GitHub, &answer).unwrap(), None);
        // A write's errors say why it was refused, whatever their type.
        let refused = data::<Viewer>(Forge::GitHub, &answer).unwrap_err();
        assert_eq!(refused.reason(), Kind::Declined);
        for errors in [
            r#"[{"type": "NOT_FOUND", "path": ["viewer", "login"]}]"#,
            r#"[{"type": "NOT_FOUND", "path": [0]}]"#,
            r#"[{"type": "NOT_FOUND", "path": "viewer"}]"#,
            r#"[{"type": "NOT_FOUND"}]"#,
            r#"[{"type": "FORBIDDEN", "path": ["viewer"]}]"#,
            r#"[{"type": "NOT_FOUND", "path": ["viewer"]}, {"message": "x"}]"#,
        ] {
            let body = format!(r#"{{"errors": {errors}}}"#);
            let error = found::<Viewer>(Forge::GitHub, &response(200, &[], &body)).unwrap_err();
            assert_eq!(error.reason(), Kind::Declined, "{errors}");
        }
        let read = found::<Viewer>(
            Forge::GitHub,
            &response(200, &[], r#"{"data": {"login": "a"}}"#),
        );
        assert!(read.unwrap().is_some());
    }

    #[test]
    fn an_error_of_its_own_kind_is_not_the_limit_the_fields_say() {
        let none_left = [("x-ratelimit-remaining", "0")];
        let read = |body: &str| {
            data::<Viewer>(Forge::GitHub, &response(200, &none_left, body))
                .unwrap_err()
                .reason()
        };
        for typed in [
            r#"{"errors": [{"type": "FORBIDDEN", "message": "Resource not accessible"}]}"#,
            r#"{"errors": [{"extensions": {"code": "undefinedField"}, "message": "Field 'x' doesn't exist"}]}"#,
            r#"{"errors": [{"message": "x"}, {"type": "NOT_FOUND"}]}"#,
        ] {
            assert_eq!(read(typed), Kind::Declined, "{typed}");
        }
        for untyped in [
            r#"{"errors": [{"message": "x"}]}"#,
            r#"{"errors": [{"type": "RATE_LIMITED"}, {"type": "FORBIDDEN"}]}"#,
            r#"{"errors": [{"extensions": {"code": "RATE_LIMITED"}}]}"#,
            r#"{"errors": [{"type": 1, "extensions": {"code": ["X"]}}]}"#,
            r#"{"errors": [{"extensions": "X"}]}"#,
        ] {
            assert_eq!(read(untyped), Kind::RateLimited, "{untyped}");
        }
    }

    #[test]
    fn a_connection_s_page_is_read_with_where_the_next_begins() {
        let read = |value: Value| {
            let connection: Connection<u64> = serde_json::from_value(value).unwrap();
            connection.graphed(|node| {
                if node == 0 {
                    return Err(Error::new(Kind::Missing));
                }
                Ok((
                    lunarlight_http::Stamped::new(node.to_string(), None),
                    Some(node),
                ))
            })
        };
        let next =
            read(json!({"nodes": [1, 2], "pageInfo": {"hasNextPage": true, "endCursor": "Mg"}}))
                .unwrap();
        assert_eq!(next.after.as_deref(), Some("Mg"));
        assert_eq!(next.weighed.len(), 2);
        let last = read(json!({"nodes": [], "pageInfo": {"hasNextPage": false, "endCursor": "x"}}))
            .unwrap();
        assert_eq!((last.after, last.weighed.len()), (None, 0));
        assert_eq!((next.total, last.total), (None, None));
        let counted = json!({"nodes": [], "pageInfo": {"hasNextPage": false}, "totalCount": 7});
        assert_eq!(read(counted).unwrap().total, Some(7));
        let unknown = json!({"nodes": [], "pageInfo": {"hasNextPage": false}, "totalCount": null});
        assert_eq!(read(unknown).unwrap().total, None);
        let uncursored =
            read(json!({"nodes": [1], "pageInfo": {"hasNextPage": true, "endCursor": null}}));
        assert_eq!(
            uncursored.err().map(|error| error.reason()),
            Some(Kind::Malformed)
        );
        let refused = read(json!({"nodes": [0], "pageInfo": {"hasNextPage": false}}));
        assert_eq!(
            refused.err().map(|error| error.reason()),
            Some(Kind::Missing)
        );
    }

    #[test]
    fn a_global_id_names_its_number_where_it_is_of_its_kind() {
        let project = "gid://gitlab/Project/";
        assert_eq!(
            global_number("gid://gitlab/Project/42", project).unwrap(),
            42
        );
        assert_eq!(
            global_number("gid://gitlab/Project/9007199254740991", project).unwrap(),
            MOST_NUMBER
        );
        for id in [
            "gid://gitlab/Project/",
            "gid://gitlab/Project/+1",
            "gid://gitlab/Project/1a",
            "gid://gitlab/Group/1",
            "42",
            "gid://gitlab/Project/9007199254740992",
            "gid://gitlab/Project/99999999999999999999",
        ] {
            assert_eq!(
                global_number(id, project).unwrap_err().reason(),
                Kind::Malformed,
                "{id}"
            );
        }
    }
}

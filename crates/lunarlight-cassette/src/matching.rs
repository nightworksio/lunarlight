//! Which requests are the same.

use std::cell::OnceCell;
use std::fmt;
use std::sync::Arc;

use lunarlight_http::form::{Form, Limits};
use lunarlight_http::{PathTemplate, Request};
use lunarlight_secret::{SecretText, Segment};
use serde_json::Value;

use crate::body::Body;
use crate::cassette::{Asked, address};
use crate::marker::{Marked, covers};

type Predicate = Arc<dyn Fn(&Body, &[u8]) -> bool + Send + Sync>;

/// When a request is the one that was recorded.
///
/// The rules are the test's and not the file's: which difference matters
/// depends on what is tested. Without any, a request is the same where its
/// method, its URL and its body are, and no header is compared. A marker in
/// what was recorded stands for any text, and two bodies of JSON are the same
/// where they say the same.
#[derive(Clone, Default)]
pub struct Matching {
    paths: Vec<PathTemplate>,
    query: Option<Vec<String>>,
    headers: Vec<String>,
    body: Option<Predicate>,
}

impl Matching {
    /// Also takes two paths for the same where both are paths of
    /// `template`, `/notes/{id}`, whatever their values: each a run of one
    /// character or more within its segment, as
    /// [`PathTemplate::matches`] reads one.
    #[must_use]
    pub fn path(mut self, template: PathTemplate) -> Self {
        self.paths.push(template);
        self
    }

    /// Compares the query by the values of `keys` alone, in whatever order the
    /// keys are and however the values are encoded. Without keys it is not
    /// compared. Each query is read as a form is, within a form's own
    /// limits: a mebibyte and a thousand fields. A request whose query is
    /// more, or recorded with more, is not the same as any.
    #[must_use]
    pub fn query(mut self, keys: &[&str]) -> Self {
        self.query = Some(keys.iter().map(|&key| key.to_owned()).collect());
        self
    }

    /// Also compares the header `name`, every value of it.
    ///
    /// Where the recording names the secrets in it, the request may not
    /// carry a secret of another name in their place: the right token, and
    /// not just a token. A secret that has no name is taken for the right
    /// one, and a name the recording holds that the request has no secret
    /// of is matched by its name alone. So a request AWS signs with
    /// credentials a test made up, whose key id has no name and whose
    /// signature is named `X-Amz-Signature` as in every signed request,
    /// matches the `Authorization` recorded with the key id's name, where
    /// the clock stands at the day of the recording, which the header's
    /// scope holds.
    #[must_use]
    pub fn header(mut self, name: &str) -> Self {
        self.headers.push(name.to_owned());
        self
    }

    /// Compares two bodies by `same`, which is given the recorded one and what
    /// was sent.
    #[must_use]
    pub fn body(mut self, same: impl Fn(&Body, &[u8]) -> bool + Send + Sync + 'static) -> Self {
        self.body = Some(Arc::new(same));
        self
    }

    /// Whether `request` is the one `recorded` was.
    #[must_use]
    pub fn matches(&self, recorded: &Asked, request: &Request) -> bool {
        self.same(recorded, &Sent::new(request))
    }

    /// The same of a request that is compared with one exchange after another.
    pub(crate) fn same(&self, recorded: &Asked, sent: &Sent<'_>) -> bool {
        let request = sent.request;
        recorded.method == request.method.as_str()
            && agrees_by_name(&recorded.url, &request.url)
            && self.same_url(&recorded.url, &address(&request.url.expose()))
            && self
                .headers
                .iter()
                .all(|name| same_header(name, recorded, request))
            && match &self.body {
                Some(same) => same(&recorded.body, &request.body),
                None => same_body(&recorded.body, sent),
            }
    }

    fn same_url(&self, recorded: &str, asked: &str) -> bool {
        let ((origin, path, query), asked) = (apart(recorded), apart(asked));
        let templated = || {
            let mut templates = self.paths.iter();
            templates.any(|template| {
                template.matches(path).is_some() && template.matches(asked.1).is_some()
            })
        };
        covers(origin, asked.0)
            && (covers(path, asked.1) || templated())
            && match &self.query {
                None => covers(query, asked.2),
                Some(keys) => same_query(keys, query, asked.2),
            }
    }
}

/// A request that was sent, whose body is read as JSON at most once, however
/// many exchanges it is compared with.
pub(crate) struct Sent<'r> {
    request: &'r Request,
    json: OnceCell<Option<Value>>,
}

impl<'r> Sent<'r> {
    pub(crate) const fn new(request: &'r Request) -> Self {
        Self {
            request,
            json: OnceCell::new(),
        }
    }

    /// What `text`, which its body is, says as JSON.
    fn json(&self, text: &str) -> Option<&Value> {
        let read = || serde_json::from_str(text).ok();
        self.json.get_or_init(read).as_ref()
    }
}

/// The body's predicate is code, and is shown as being there.
impl fmt::Debug for Matching {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Matching")
            .field(
                "paths",
                &self
                    .paths
                    .iter()
                    .map(PathTemplate::as_str)
                    .collect::<Vec<_>>(),
            )
            .field("query", &self.query)
            .field("headers", &self.headers)
            .field("body", &self.body.is_some())
            .finish()
    }
}

/// The origin, the path and the query of `url`. No path and `/` are one: some
/// clients write the one for the other.
fn apart(url: &str) -> (&str, &str, &str) {
    let (url, query) = url.split_once('?').unwrap_or((url, ""));
    let host = url.find("://").map_or(0, |at| at.saturating_add(3));
    let path = url.bytes().skip(host).position(|byte| byte == b'/');
    let (origin, path) = url.split_at(path.map_or(url.len(), |at| host.saturating_add(at)));
    (origin, if path.is_empty() { "/" } else { path }, query)
}

/// Whether each of `keys` has the values in the query `asked` that it has
/// in the query `recorded`, in their order.
///
/// Each query is read once, as [`Form`] reads one, within a form's own
/// limits. One longer, or of more fields, than those read is not read, and
/// no request is the same as another where either's query is not read.
fn same_query(keys: &[String], recorded: &str, asked: &str) -> bool {
    let read = |query: &str| Form::read(query.as_bytes(), Limits::new());
    let (Ok(recorded), Ok(asked)) = (read(recorded), read(asked)) else {
        return false;
    };
    keys.iter()
        .all(|key| same_each(&values(&recorded, key), &values(&asked, key)))
}

/// Each value of `key` in `query`, decoded. A value may be a token, so it
/// stays the form's secret, and is read where it is.
fn values<'q>(query: &'q Form, key: &str) -> Vec<&'q str> {
    let values = query.all(key);
    values.map(|value| value.expose().as_str()).collect()
}

fn same_each<R: AsRef<str>, A: AsRef<str>>(recorded: &[R], asked: &[A]) -> bool {
    let each = || recorded.iter().zip(asked);
    recorded.len() == asked.len()
        && each().all(|(recorded, asked)| covers(recorded.as_ref(), asked.as_ref()))
}

fn same_header(name: &str, recorded: &Asked, request: &Request) -> bool {
    let recorded = recorded.headers.iter();
    let recorded: Vec<&str> = recorded
        .filter(|(held, _)| held.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
        .collect();
    let sent: Vec<&SecretText> = request.headers.all(name).collect();
    let values: Vec<_> = sent.iter().map(|value| value.expose()).collect();
    let values: Vec<&str> = values.iter().map(|value| value.as_str()).collect();
    let mut each = recorded.iter().zip(&sent);
    same_each(&recorded, &values) && each.all(|(recorded, sent)| agrees_by_name(recorded, sent))
}

/// Whether the secrets `sent` names agree with those `recorded` names: they
/// part only where each names a secret the other does not, as where a test
/// sends another token than the one recorded.
///
/// A name the recording alone holds is matched by its name alone: the
/// request has no secret under it, as a test that makes up a token, or
/// signs with credentials of its own, has none. A name the request alone
/// holds is one the recording did not write, as one made without names
/// did not.
fn agrees_by_name(recorded: &str, sent: &SecretText) -> bool {
    let sent: Vec<String> = sent
        .segments()
        .iter()
        .filter_map(|segment| match segment {
            Segment::Secret(secret) if secret.name().is_some() => Some(secret.to_string()),
            _ => None,
        })
        .collect();
    let recorded: Vec<&str> = Marked::new(recorded).named().collect();
    let sent_alone = sent.iter().any(|name| !recorded.contains(&name.as_str()));
    let recorded_alone = recorded
        .iter()
        .any(|marker| !sent.iter().any(|name| name == marker));
    !(sent_alone && recorded_alone)
}

/// Whether `sent` is the `recorded` body, which any is where that was left out.
fn same_body(recorded: &Body, sent: &Sent<'_>) -> bool {
    let Some(bytes) = recorded.bytes() else {
        return true;
    };
    let texts = (
        std::str::from_utf8(bytes),
        std::str::from_utf8(&sent.request.body),
    );
    let (Ok(recorded), Ok(asked)) = texts else {
        return bytes == sent.request.body;
    };
    covers(recorded, asked)
        || sent.json(asked).is_some_and(|asked| {
            serde_json::from_str(recorded).is_ok_and(|recorded| says(&recorded, asked))
        })
}

/// Whether `asked` says what `recorded` does. A marker that is a whole string
/// also stands for what is no string.
fn says(recorded: &Value, asked: &Value) -> bool {
    match (recorded, asked) {
        (Value::String(recorded), Value::String(asked)) => covers(recorded, asked),
        (Value::String(recorded), _) => crate::marker::alone(recorded),
        (Value::Array(recorded), Value::Array(asked)) => {
            let mut each = recorded.iter().zip(asked);
            recorded.len() == asked.len() && each.all(|(recorded, asked)| says(recorded, asked))
        }
        (Value::Object(recorded), Value::Object(asked)) => {
            let mut each = recorded.iter();
            recorded.len() == asked.len()
                && each.all(|(name, held)| asked.get(name).is_some_and(|asked| says(held, asked)))
        }
        _ => recorded == asked,
    }
}

#[cfg(test)]
mod tests;

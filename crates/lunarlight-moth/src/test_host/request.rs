//! A request a test writes part by part, and asks its host.

use std::fmt;
use std::task::Poll;

use http::header::{CONTENT_TYPE, HOST};
use http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Uri};
#[cfg(feature = "socket")]
use lunarlight_encoding::encode_base64;
use lunarlight_encoding::percent::{Kept, encode};
use lunarlight_http::media;
use serde::Serialize;

use super::{TestAnswer, TestHost};
use crate::Hold;

/// Who a test's request is made as: what puts on a request's headers what
/// says so, such as the cookie of a session begun in the application's
/// store, or a bearer token signed with one of its keys.
///
/// A feature crate that signs requests in gives a test one, so that the
/// test acts as someone through the application's own admission and
/// guards, as a browser or a client would.
pub trait Actor {
    /// `headers` saying the request is this actor's.
    fn signs(&self, headers: &mut HeaderMap);
}

/// One part of a form posted in parts.
struct Field {
    /// Its name, and the file's name and media type where it is a file.
    name: String,
    file: Option<(String, String)>,
    content: Vec<u8>,
}

/// A request a test writes, for [`TestHost`] to answer: its method and
/// path, then its query, its headers, its body and who makes it, each
/// added by a method that hands the request back.
///
/// It is sent to `localhost` unless it is given a `Host` of its own. A
/// part that cannot be written, such as a header's name that is no token,
/// is told when the request is sent, as the [`AskError`] that names it.
///
/// ```
/// use lunarlight_moth::{App, Form, TestHost};
/// use serde::Deserialize;
///
/// #[derive(Deserialize)]
/// struct Note {
///     title: String,
/// }
///
/// async fn add(Form(note): Form<Note>) -> String {
///     format!("added {}", note.title)
/// }
///
/// let app = App::new(()).post("/notes", add)?;
/// let std::task::Poll::Ready(host) = lunarlight_port::poll_once(TestHost::start(app)) else {
///     return Err("an application with no start steps starts when it is first polled".into());
/// };
/// let host = host?;
/// let answer = host.post("/notes").form(&[("title", "milk & eggs")]).answer()?;
/// answer.status(200)?.text("added milk & eggs")?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[must_use = "a request is asked when it is sent"]
pub struct TestRequest<'h, C, K: Hold> {
    host: &'h TestHost<C, K>,
    method: Method,
    path: String,
    query: String,
    headers: HeaderMap,
    body: Vec<u8>,
    fields: Vec<Field>,
    fault: Option<AskError>,
}

impl<'h, C: Send + Sync + 'static, K: Hold> TestRequest<'h, C, K> {
    /// A request made with `method` for `path`, with no query, no header
    /// and no body.
    pub(super) fn new(host: &'h TestHost<C, K>, method: Method, path: &str) -> Self {
        Self {
            host,
            method,
            path: path.to_owned(),
            query: String::new(),
            headers: HeaderMap::new(),
            body: Vec::new(),
            fields: Vec::new(),
            fault: None,
        }
    }

    /// The same, with `name=value` added to its query, each
    /// percent-encoded.
    pub fn query(mut self, name: &str, value: &str) -> Self {
        if !self.query.is_empty() {
            self.query.push('&');
        }
        self.query.push_str(&pair(name, value));
        self
    }

    /// The same, with the header `name: value` added: a name given twice
    /// is sent twice.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        match (HeaderName::try_from(name), HeaderValue::try_from(value)) {
            (Ok(name), Ok(value)) => {
                self.headers.append(name, value);
            }
            _ => self.fault(AskError::Header),
        }
        self
    }

    /// The same, with `body` as its body, said to be `media`.
    pub fn body(mut self, media: &str, body: impl Into<Vec<u8>>) -> Self {
        match HeaderValue::try_from(media) {
            Ok(media) => {
                self.headers.insert(CONTENT_TYPE, media);
            }
            Err(_) => self.fault(AskError::Header),
        }
        self.body = body.into();
        self.fields.clear();
        self
    }

    /// The same, with `value` written as JSON as its body.
    pub fn json<T: Serialize + ?Sized>(mut self, value: &T) -> Self {
        if let Ok(body) = serde_json::to_vec(value) {
            return self.body(media::JSON, body);
        }
        self.fault(AskError::Json);
        self
    }

    /// The same, with `fields` as its body, written as a form's fields
    /// are, each name and value percent-encoded.
    pub fn form(self, fields: &[(&str, &str)]) -> Self {
        let written: Vec<_> = fields
            .iter()
            .map(|(name, value)| pair(name, value))
            .collect();
        self.body(media::FORM, written.join("&"))
    }

    /// The same, with the field `name` of `value` added to its body, a
    /// form posted in parts (RFC 7578).
    pub fn part(mut self, name: &str, value: &str) -> Self {
        self.fields.push(Field {
            name: name.to_owned(),
            file: None,
            content: value.as_bytes().to_vec(),
        });
        self
    }

    /// The same, with a file added to its body, a form posted in parts:
    /// the field `name` holds `content`, said to be `media`, under the
    /// name `file_name`.
    pub fn file(
        mut self,
        name: &str,
        file_name: &str,
        media: &str,
        content: impl Into<Vec<u8>>,
    ) -> Self {
        if media.chars().any(char::is_control) {
            self.fault(AskError::Part);
        }
        self.fields.push(Field {
            name: name.to_owned(),
            file: Some((file_name.to_owned(), media.to_owned())),
            content: content.into(),
        });
        self
    }

    /// The same, made as `actor`: what says so is put on its headers.
    pub fn acting(mut self, actor: &(impl Actor + ?Sized)) -> Self {
        actor.signs(&mut self.headers);
        self
    }

    /// The same, asking to be upgraded to a WebSocket, as RFC 6455 has a
    /// client ask it: what a route of [`App::socket`](crate::App::socket)
    /// answers `101`, whose socket [`TestAnswer::socket`] hands the test.
    #[cfg(feature = "socket")]
    pub fn upgrading(self) -> Self {
        // A client draws its key, which tells its answer from another's: a
        // test has one answer.
        let key = encode_base64(&[0; 16]);
        self.header("upgrade", "websocket")
            .header("connection", "upgrade")
            .header("sec-websocket-version", "13")
            .header("sec-websocket-key", &key)
    }

    /// The answer to it, of an application that answers when it is first
    /// polled, with a stream of events it holds left open, as
    /// [`TestHost::opened`] says.
    ///
    /// # Errors
    ///
    /// As [`answer`](Self::answer) says.
    #[cfg(feature = "sse")]
    pub fn opened(self) -> Result<TestAnswer, AskError> {
        let host = self.host;
        let answering = host.opened(self.written()?);
        match lunarlight_port::poll_once(answering) {
            Poll::Ready(answer) => Ok(TestAnswer::new(answer)),
            Poll::Pending => Err(AskError::Waits),
        }
    }

    /// The answer to it, once the application gives one: for an
    /// application whose ports wait, which the test's runtime drives.
    ///
    /// # Errors
    ///
    /// [`AskError`], which names the part of it that cannot be written.
    pub fn send(self) -> impl Future<Output = Result<TestAnswer, AskError>> + Send + 'h {
        let host = self.host;
        let written = self.written();
        async move { Ok(TestAnswer::new(Box::pin(host.answer(written?)).await)) }
    }

    /// The answer to it, of an application that answers when it is first
    /// polled, as one made of fakes does: no executor is needed.
    ///
    /// # Errors
    ///
    /// [`AskError`], which names the part of it that cannot be written, or
    /// [`AskError::Waits`] where the application did not answer at once.
    pub fn answer(self) -> Result<TestAnswer, AskError> {
        match lunarlight_port::poll_once(self.send()) {
            Poll::Ready(answer) => answer,
            Poll::Pending => Err(AskError::Waits),
        }
    }

    /// Keeps `fault` as why the request is not sent, unless an earlier
    /// part already is.
    fn fault(&mut self, fault: AskError) {
        if self.fault.is_none() {
            self.fault = Some(fault);
        }
    }

    /// The request, as a host is handed one.
    fn written(mut self) -> Result<Request<Vec<u8>>, AskError> {
        if let Some(fault) = self.fault {
            return Err(fault);
        }
        if !self.path.starts_with('/') {
            return Err(AskError::Target);
        }
        let target = if self.query.is_empty() {
            self.path
        } else {
            format!("{}?{}", self.path, self.query)
        };
        let target = Uri::try_from(target).map_err(|_| AskError::Target)?;
        if !self.fields.is_empty() {
            let boundary = boundary(&self.fields);
            let media = format!("multipart/form-data; boundary={boundary}");
            // Its boundary is ASCII, which a header's value holds as it is.
            if let Ok(media) = HeaderValue::try_from(media) {
                self.headers.insert(CONTENT_TYPE, media);
            }
            self.body = parts(&self.fields, &boundary);
        }
        if !self.headers.contains_key(HOST) {
            self.headers
                .insert(HOST, HeaderValue::from_static("localhost"));
        }
        let mut request = Request::new(self.body);
        *request.method_mut() = self.method;
        *request.uri_mut() = target;
        *request.headers_mut() = self.headers;
        Ok(request)
    }
}

/// Its method and its path, without its credentials: its headers may carry a credential, and its
/// body is the test's.
impl<C, K: Hold> fmt::Debug for TestRequest<'_, C, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TestRequest")
            .field("method", &self.method)
            .field(
                "path",
                &lunarlight_withheld::path_without_credentials(&self.path),
            )
            .finish_non_exhaustive()
    }
}

/// `name=value`, each percent-encoded as a form's field is.
fn pair(name: &str, value: &str) -> String {
    let written = |text: &str| encode(text.as_bytes(), Kept::FORM);
    format!("{}={}", written(name), written(value))
}

/// A boundary no content of `fields` holds a line of: the first of
/// `moth-test-0`, `moth-test-1` and so on that none holds after `--`.
///
/// One of the first is always free. A line that is held ends at a byte of
/// some content, and no two of them end at the same byte, so the contents
/// hold no more of these lines than they have bytes: of one more than that
/// many, one is held by none.
fn boundary(fields: &[Field]) -> String {
    let bytes: usize = fields.iter().map(|field| field.content.len()).sum();
    let mut boundaries = (0..=bytes).map(|number| format!("moth-test-{number}"));
    let free = boundaries.find(|boundary| {
        let line = format!("--{boundary}");
        !fields
            .iter()
            .any(|field| holds(&field.content, line.as_bytes()))
    });
    free.unwrap_or_default()
}

/// Whether `content` holds `line` anywhere in it.
fn holds(content: &[u8], line: &[u8]) -> bool {
    content.windows(line.len()).any(|window| window == line)
}

/// `fields` as the body of a form posted in parts by `boundary`.
fn parts(fields: &[Field], boundary: &str) -> Vec<u8> {
    // A name is written as a browser writes one, with the three
    // characters that would end it or its line as escapes.
    let quoted = |name: &str| {
        name.replace('"', "%22")
            .replace('\r', "%0D")
            .replace('\n', "%0A")
    };
    let mut body = Vec::new();
    for field in fields {
        let file = field.file.as_ref().map(|(name, media)| {
            format!("; filename=\"{}\"\r\nContent-Type: {media}", quoted(name))
        });
        let head = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"{}\r\n\r\n",
            quoted(&field.name),
            file.unwrap_or_default()
        );
        body.extend_from_slice(head.as_bytes());
        body.extend_from_slice(&field.content);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

/// Why a test's request was not answered: the part of it that cannot be
/// written, or an application that did not answer at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum AskError {
    /// Its path does not start with `/`, or is with its query no target
    /// of a request.
    Target,
    /// A header's name is no token, or its value, or a body's media
    /// type, is not what a header holds.
    Header,
    /// The value given as its JSON body cannot be written as JSON.
    Json,
    /// A file's media type holds a control character.
    Part,
    /// The application did not answer when it was first polled: something
    /// it asks waits.
    Waits,
}

impl AskError {
    /// Its name, as a log and a test write it.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Target => "target",
            Self::Header => "header",
            Self::Json => "json",
            Self::Part => "part",
            Self::Waits => "waits",
        }
    }
}

impl fmt::Display for AskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Target => "a test's request is for a path that is no target of a request",
            Self::Header => "a test's request has a header that cannot be written",
            Self::Json => "a test's request has a body that cannot be written as JSON",
            Self::Part => "a test's request has a file whose media type cannot be written",
            Self::Waits => "the application did not answer a test's request at once",
        })
    }
}

impl std::error::Error for AskError {}

#[cfg(test)]
mod tests;

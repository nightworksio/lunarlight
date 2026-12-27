//! One question an application's page asks its API.

use std::fmt;

use lunarlight_http::{Headers, IdempotencyKey, Method, Request, encode_segment, media};
use lunarlight_secret::SecretText;
use lunarlight_secret::withheld::path_without_credentials;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::error::ClientError;
use crate::reading::{Json, Or, Reading};

/// A question: a method, a path of the application's own, a body, and what
/// its answer is read as, `R`.
///
/// It asks for nothing back until it says otherwise, as a delete does.
pub struct Ask<R = Json<()>> {
    method: Method,
    target: String,
    headers: Headers,
    body: Vec<u8>,
    most: Option<usize>,
    key: Option<IdempotencyKey>,
    reading: R,
}

impl Ask {
    /// The question of `method` at `path`, which begins with `/` and is
    /// written as a URL writes one: a value in it is encoded by the caller,
    /// as `lunarlight_http::PathTemplate` fills one in.
    #[must_use]
    pub fn new(method: Method, path: &str) -> Self {
        Self {
            method,
            target: path.to_owned(),
            headers: Headers::new(),
            body: Vec::new(),
            most: None,
            key: None,
            reading: Json::new(),
        }
    }

    /// A `GET` of `path`.
    #[must_use]
    pub fn get(path: &str) -> Self {
        Self::new(Method::Get, path)
    }

    /// A `POST` to `path`.
    #[must_use]
    pub fn post(path: &str) -> Self {
        Self::new(Method::Post, path)
    }

    /// A `PUT` of `path`.
    #[must_use]
    pub fn put(path: &str) -> Self {
        Self::new(Method::Put, path)
    }

    /// A `PATCH` of `path`.
    #[must_use]
    pub fn patch(path: &str) -> Self {
        Self::new(Method::Patch, path)
    }

    /// A `DELETE` of `path`.
    #[must_use]
    pub fn delete(path: &str) -> Self {
        Self::new(Method::Delete, path)
    }
}

impl<R: Reading> Ask<R> {
    /// The question, `status` of which is read as JSON of `T` too, and is an
    /// answer and no failure: [`Either::Other`](crate::Either::Other). A
    /// problem on `status` is a failure still.
    #[must_use]
    pub fn or<T: DeserializeOwned + Send>(self, status: u16) -> Ask<Or<R, T>> {
        self.reading(|first| Or::new(first, status))
    }
}

impl<R> Ask<R> {
    /// The question, with `name` of `value` in its query, each encoded, after
    /// the ones it has.
    #[must_use]
    pub fn query(mut self, name: &str, value: &str) -> Self {
        self.target
            .push(if self.target.contains('?') { '&' } else { '?' });
        self.target.push_str(&encode_segment(name));
        self.target.push('=');
        self.target.push_str(&encode_segment(value));
        self
    }

    /// The question, with `name` of `value` among its headers, in place of
    /// any it has.
    #[must_use]
    pub fn header(mut self, name: &str, value: SecretText) -> Self {
        self.headers.set(name, value);
        self
    }

    /// The question, with `body` as its JSON body. A number that is not
    /// finite is written as `null`, which JSON has for it.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsendable`](crate::Kind::Unsendable) where `body` cannot be
    /// written as JSON, as a map whose keys are no texts cannot.
    pub fn json<B: Serialize + ?Sized>(self, body: &B) -> Result<Self, ClientError> {
        let body = serde_json::to_vec(body)
            .map_err(|_| ClientError::unsendable("its body cannot be written as JSON"))?;
        let mut asked = self.header("content-type", SecretText::plain(media::JSON));
        asked.body = body;
        Ok(asked)
    }

    /// The question, named by `key`, so that an application that keeps the
    /// key does it once however often it is asked. Asking again after a
    /// failure takes the same key.
    #[must_use]
    pub fn idempotent(mut self, key: &IdempotencyKey) -> Self {
        self.key = Some(key.clone());
        self
    }

    /// The question, whose answer is read to `bytes` at most.
    #[must_use]
    pub fn at_most(mut self, bytes: usize) -> Self {
        self.most = Some(bytes);
        self
    }

    /// The question, a success of which is read as JSON of `T`.
    #[must_use]
    pub fn reads<T: DeserializeOwned + Send>(self) -> Ask<Json<T>> {
        self.reading(|_| Json::new())
    }

    /// The question, whose answer is read as `reading` makes of how it was.
    #[must_use]
    pub fn reading<N: Reading>(self, reading: impl FnOnce(R) -> N) -> Ask<N> {
        Ask {
            method: self.method,
            target: self.target,
            headers: self.headers,
            body: self.body,
            most: self.most,
            key: self.key,
            reading: reading(self.reading),
        }
    }

    /// Its path and its query.
    #[must_use]
    pub fn target(&self) -> &str {
        &self.target
    }

    /// The request to `url`, its target below an address, and how its answer
    /// is read.
    pub(crate) fn request(self, url: SecretText) -> (Request, R) {
        let mut request = Request::new(self.method, url)
            .accepting(ACCEPT)
            .body(self.body);
        for (name, value) in &self.headers {
            request = request.replacing(name, value.clone());
        }
        if let Some(most) = self.most {
            request = request.at_most(most);
        }
        if let Some(key) = &self.key {
            request = request.idempotent(key);
        }
        (request, self.reading)
    }
}

/// What it asks, without the credentials of its path, and how long its body
/// is and not what it says: a person's password is in the body they sign in
/// with.
impl<R: fmt::Debug> fmt::Debug for Ask<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ask")
            .field("method", &self.method)
            .field("target", &path_without_credentials(&self.target))
            .field("headers", &self.headers)
            .field("body", &format_args!("{} bytes", self.body.len()))
            .field("reading", &self.reading)
            .finish_non_exhaustive()
    }
}

/// What a question asks for: JSON, and a problem where it is refused.
const ACCEPT: &str = "application/json, application/problem+json";

#[cfg(test)]
mod tests;

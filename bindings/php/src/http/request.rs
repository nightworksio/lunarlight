//! `Lunarlight\Http\Request`: one request, as a value, before any client
//! sees it.
//!
//! Its URL and its headers may carry secrets, so each is held as the crate
//! holds it, a `SecretText`, and handed over only through a method; its
//! body may carry a credential, and is a `Secret`. A dump shows its method,
//! its URL withheld, the names of its headers and its body's length. Each
//! change answers a new request, as the crate's builders do.
//!
//! A secret bound to hosts holds the request to them, wherever it is
//! written: in its URL, in a header, in a body sealed from a text, or as
//! the body itself, which keeps its name and its hosts beside its bytes.

use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::{
    HeaderCredential, Headers, HttpError, IdempotencyKey, Method, body_of, changed, headed,
    header_value_of, headers_of, held, secret_text, url_of,
};
use crate::number;
use crate::secret::{Carried, Misdirected, Secret, SecretText};

/// One request: what it does, to which URL, with which headers and body,
/// and how much of its answer is read. A header given that cannot be
/// written as one header is not held, and `unsendable()` says why: no
/// client sends it.
#[php_class]
#[php(name = "Lunarlight\\Http\\Request")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Default)]
pub struct Request(pub(crate) Option<lunarlight_http::Request>);

#[php_impl]
impl Request {
    /// The most bytes of an answer's body a request reads where nothing
    /// says otherwise: 32 MiB.
    const MOST: i64 = 32 << 20;

    /// A request `method` to `url`, a text, a `Secret` or a `SecretText`,
    /// with no headers and no body. A text is held as plain: a token in
    /// one is withheld where the request is shown, and one handed over as
    /// a `Secret` is never shown.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `url` is none of those.
    #[php(sensitive(url))]
    pub fn __construct(method: Method, url: &Zval) -> Result<Self, PhpException> {
        Ok(Self(Some(lunarlight_http::Request::new(
            method.read(),
            url_of(url)?,
        ))))
    }

    /// What it does to the resource.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    #[php(getter)]
    pub fn get_method(&self) -> Result<Method, PhpException> {
        Ok(Method::of_read(held(self.0.as_ref())?.method))
    }

    /// The most bytes of its answer's body it asked to read, or `null`
    /// where it asked for no ceiling of its own.
    ///
    /// # Errors
    ///
    /// As `method`.
    #[php(getter)]
    pub fn get_most(&self) -> Result<Option<i64>, PhpException> {
        Ok(held(self.0.as_ref())?.most.map(number::whole))
    }

    /// Whether its body carries a secret, and is shown by its length alone
    /// even where bodies are shown.
    ///
    /// # Errors
    ///
    /// As `method`.
    #[php(getter)]
    pub fn get_sealed(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.sealed)
    }

    /// Whether sending it again changes nothing, though its method is not
    /// `GET` or `HEAD`, as the caller said.
    ///
    /// # Errors
    ///
    /// As `method`.
    #[php(getter)]
    pub fn get_repeatable(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.repeatable)
    }

    /// Its URL.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn url(&self) -> Result<SecretText, PhpException> {
        Ok(secret_text(held(self.0.as_ref())?.url.clone()))
    }

    /// Its headers, in order.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn headers(&self) -> Result<Headers, PhpException> {
        headers_of(self.0.as_ref(), |request| &request.headers)
    }

    /// Its body, empty where it has none, as a `Secret`: a body may carry
    /// a credential.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn payload(&self) -> Result<Secret, PhpException> {
        Ok(Secret::made(&held(self.0.as_ref())?.body, None))
    }

    /// The same request with the header `name` added, as `Headers::with()`
    /// adds it.
    ///
    /// # Errors
    ///
    /// As `method`, and a `TypeError` where `value` is neither a text, a
    /// `Secret` nor a `SecretText`.
    #[php(sensitive(value))]
    pub fn header(&self, name: &str, value: &Zval) -> Result<Self, PhpException> {
        headed(self.0.as_ref(), name, value).map(Self)
    }

    /// The same request with the header `name` set to `value` alone, as
    /// `Headers::replacing()` sets it.
    ///
    /// # Errors
    ///
    /// As `header()`.
    #[php(sensitive(value))]
    pub fn replacing(&self, name: &str, value: &Zval) -> Result<Self, PhpException> {
        let value = header_value_of(name, value)?;
        self.changed(|request| request.replacing(name, value))
    }

    /// The same request carrying `token` as its bearer token.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn bearer(&self, token: &HeaderCredential) -> Result<Self, PhpException> {
        let token = held(token.0.as_ref())?;
        self.changed(|request| request.bearer(token))
    }

    /// The same request asking for a body of the media type `kind`.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn accepting(&self, kind: &str) -> Result<Self, PhpException> {
        self.changed(|request| request.accepting(kind))
    }

    /// The same request saying who sends it, by its `User-Agent`.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn identified(&self, agent: &str) -> Result<Self, PhpException> {
        self.changed(|request| request.identified(agent))
    }

    /// The same request, asking only for what changed since `etag` and
    /// `last_modified`, each where an earlier answer gave it and a header
    /// can carry it back.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn conditional(
        &self,
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> Result<Self, PhpException> {
        self.changed(|request| request.conditional(etag, last_modified))
    }

    /// The same request with `body`: a text, sent and shown as it is, or a
    /// `Secret`, sent as it is and shown by its length alone. A `Secret`
    /// bound to hosts holds the request to them, as one a sealed body is
    /// written from does.
    ///
    /// # Errors
    ///
    /// As `method`, and a `TypeError` where `body` is neither.
    #[php(sensitive(body))]
    pub fn body(&self, body: &Zval) -> Result<Self, PhpException> {
        let carried = body.extract::<ClassRef<Secret>>();
        let carried = carried.and_then(|secret| secret.0.carried());
        let (body, sealed) = body_of(body)?;
        self.changed(|request| {
            if sealed {
                let mut kept = request.sealed_body(body);
                kept.carries = carried.into_iter().collect();
                kept
            } else {
                request.body(body)
            }
        })
    }

    /// The same request with `body` as its sealed body, keeping the name
    /// and the hosts of each bound secret in it beside the bytes: the one
    /// way a secret bound to hosts reaches a body and still holds the
    /// request to them.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn sealed_from(&self, body: &SecretText) -> Result<Self, PhpException> {
        self.changed(|request| request.sealed_from(&body.0))
    }

    /// What it keeps of each bound secret its body was written from, in
    /// their order: the name and the hosts, without the value.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn carries(&self) -> Result<Vec<Carried>, PhpException> {
        let carries = held(self.0.as_ref())?.carries.iter().cloned();
        Ok(carries.map(Carried::of).collect())
    }

    /// The first bound secret it carries that may not be sent to its own
    /// URL, and the host, or `null` where each may.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn misdirected(&self) -> Result<Option<Misdirected>, PhpException> {
        let refused = held(self.0.as_ref())?.misdirected();
        Ok(refused.map(Misdirected::of))
    }

    /// The first bound secret it carries that may not be sent to `url`, a
    /// text, a `Secret` or a `SecretText`, and the host, or `null` where
    /// each may: what follows a redirect asks it of the URL the redirect
    /// leads to before it follows.
    ///
    /// # Errors
    ///
    /// As `method`, and a `TypeError` where `url` is none of those.
    #[php(sensitive(url))]
    pub fn misdirected_to(&self, url: &Zval) -> Result<Option<Misdirected>, PhpException> {
        let refused = held(self.0.as_ref())?.misdirected_to(&url_of(url)?);
        Ok(refused.map(Misdirected::of))
    }

    /// The same request sending `body`, which is JSON, saying so by its
    /// `Content-Type` and asking for JSON back by its `Accept`.
    ///
    /// # Errors
    ///
    /// As `method`.
    #[php(sensitive(body))]
    pub fn json(&self, body: &str) -> Result<Self, PhpException> {
        self.changed(|request| request.json(body))
    }

    /// The same request reading at most `bytes` of its answer's body.
    ///
    /// # Errors
    ///
    /// As `method`, and a `ValueError` where `bytes` is below zero.
    pub fn at_most(&self, bytes: i64) -> Result<Self, PhpException> {
        let bytes = number::limit(bytes)?;
        self.changed(|request| request.at_most(bytes))
    }

    /// The same request reading no more than `bytes` of its answer's body,
    /// nor more than the ceiling it asked for: for a policy, which only
    /// narrows what the caller asked for.
    ///
    /// # Errors
    ///
    /// As `atMost()`.
    pub fn within(&self, bytes: i64) -> Result<Self, PhpException> {
        let bytes = number::limit(bytes)?;
        self.changed(|request| request.within(bytes))
    }

    /// The most bytes of its answer's body it reads: its ceiling, or
    /// `MOST` where it asked for none.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn reads(&self) -> Result<i64, PhpException> {
        Ok(number::whole(held(self.0.as_ref())?.reads()))
    }

    /// The same request, said to change nothing when it is sent again.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn repeatable(&self) -> Result<Self, PhpException> {
        self.changed(lunarlight_http::Request::repeatable)
    }

    /// The same request carrying `key` as its `Idempotency-Key`, and said
    /// to be repeatable.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn idempotent(&self, key: &IdempotencyKey) -> Result<Self, PhpException> {
        let key = held(key.0.as_ref())?;
        self.changed(|request| request.idempotent(key))
    }

    /// Whether it may be sent again where it failed in a way that may
    /// pass: a `GET` or a `HEAD`, or one said to be repeatable.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn repeats(&self) -> Result<bool, PhpException> {
        Ok(held(self.0.as_ref())?.repeats())
    }

    /// Why no client sends it, as the `HttpError` every client answers it
    /// with, or `null` where one may: of `unsendable` for a header that
    /// cannot be written, and of `refused`, holding the refusal, for a
    /// bound secret its URL would take elsewhere.
    ///
    /// # Errors
    ///
    /// As `method`.
    pub fn unsendable(&self) -> Result<Option<Zval>, PhpException> {
        held(self.0.as_ref())?
            .unsendable()
            .map(HttpError::object)
            .transpose()
    }

    /// The request as HTTP writes it, each secret redacted, its URL without
    /// its credentials and its body shown by its length.
    ///
    /// Where `with_body` says so it shows the URL's query, and the body in
    /// full unless it is sealed: for a dry run, which shows what would be
    /// sent, and not for a log.
    ///
    /// # Errors
    ///
    /// As `method`.
    #[php(defaults(with_body = false))]
    pub fn shown(&self, with_body: bool) -> Result<String, PhpException> {
        let request = held(self.0.as_ref())?;
        Ok(if with_body {
            request.with_body().to_string()
        } else {
            request.to_string()
        })
    }

    /// What a dump shows of it: its method, its URL withheld, the names of
    /// its headers and its body's length, and where its body carries bound
    /// secrets, the name and the hosts of each.
    ///
    /// # Errors
    ///
    /// As `method`, and memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let request = held(self.0.as_ref())?;
        let mut shown = ZendHashTable::new();
        shown.insert("method", request.method.as_str())?;
        shown.insert("url", request.url.without_credentials())?;
        let names = request.headers.iter().map(|(name, _)| name.clone());
        shown.insert("headers", names.collect::<Vec<_>>())?;
        shown.insert("body", number::whole(request.body.len()))?;
        if !request.carries.is_empty() {
            let mut listed = ZendHashTable::new();
            for carried in &request.carries {
                let hosts = carried.bound().hosts().map(ToString::to_string);
                let mut one = ZendHashTable::new();
                one.insert("name", carried.name().map(str::to_owned))?;
                one.insert("hosts", hosts.collect::<Vec<_>>())?;
                one.insert("plain", carried.bound().takes_plain())?;
                listed.push(one)?;
            }
            shown.insert("carries", listed)?;
        }
        Ok(shown)
    }
}

impl Request {
    /// The request `change` makes of a copy of this one.
    ///
    /// # Errors
    ///
    /// As `method`.
    fn changed(
        &self,
        change: impl FnOnce(lunarlight_http::Request) -> lunarlight_http::Request,
    ) -> Result<Self, PhpException> {
        changed(self.0.as_ref(), change).map(Self)
    }
}

//! `Lunarlight\Cassette\Cassette`, and what it holds: each `Exchange`, the
//! request `Asked` and how it was `Answered`, each with its `Body`.
//!
//! A cassette a recorder made holds no credential it knew of. One written
//! elsewhere may, so a URL, a header's value and a body are each behind a
//! method, and a dump shows none of them.

use ext_php_rs::binary::Binary;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_cassette::Limits;

use super::{ReadError, Refused, Scrub};
use crate::http::{Kind as _, UnansweredKind, UnconnectedKind};
use crate::number::{count, whole};
use crate::thrown::made_by_factories;

/// A body as a cassette holds it: its bytes, with whether scrubbing changed
/// them, or why it was left out. Its bytes are behind `held()`, and a dump
/// shows how many there are.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Body")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default, Clone)]
pub struct Body {
    bytes: Option<Vec<u8>>,
    scrubbed: bool,
    omitted: Option<&'static str>,
}

#[php_impl]
impl Body {
    /// Its bytes, or nothing where it was left out.
    pub fn held(&self) -> Option<Binary<u8>> {
        self.bytes.clone().map(Binary::from)
    }

    /// How many bytes it holds, or nothing where it was left out.
    #[php(getter)]
    pub fn get_length(&self) -> Option<i64> {
        self.bytes.as_ref().map(|bytes| whole(bytes.len()))
    }

    /// Whether scrubbing changed it.
    #[php(getter)]
    pub fn get_scrubbed(&self) -> bool {
        self.scrubbed
    }

    /// Why it was left out, `too_long` or `secret`, where it was.
    #[php(getter)]
    pub fn get_omitted(&self) -> Option<&'static str> {
        self.omitted
    }
}

impl Body {
    /// `body` as a cassette holds it.
    fn of(body: &lunarlight_cassette::Body) -> Self {
        match body {
            lunarlight_cassette::Body::Held { bytes, scrubbed } => Self {
                bytes: Some(bytes.clone()),
                scrubbed: *scrubbed,
                omitted: None,
            },
            lunarlight_cassette::Body::Omitted(why) => Self {
                omitted: Some(why.name()),
                ..Self::default()
            },
        }
    }
}

/// A request as a cassette holds it. Its URL and its headers are behind
/// methods.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Asked")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default, Clone)]
pub struct Asked {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Body,
}

#[php_impl]
impl Asked {
    /// Its method, as HTTP spells it.
    #[php(getter)]
    pub fn get_method(&self) -> String {
        self.method.clone()
    }

    /// Its body.
    #[php(getter)]
    pub fn get_body(&self) -> Body {
        self.body.clone()
    }

    /// Its URL, with a marker where a secret stood.
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// Each header as a pair of its name and its value, in order, with a
    /// marker where a secret stood.
    ///
    /// # Errors
    ///
    /// Memory for the list.
    pub fn headers(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        crate::http::listed(self.headers.iter().cloned())
    }
}

/// A response as a cassette holds it. Its headers are behind a method.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Answered")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default, Clone)]
pub struct Answered {
    status: i64,
    headers: Vec<(String, String)>,
    body: Body,
}

#[php_impl]
impl Answered {
    /// Its status.
    #[php(getter)]
    pub fn get_status(&self) -> i64 {
        self.status
    }

    /// Its body.
    #[php(getter)]
    pub fn get_body(&self) -> Body {
        self.body.clone()
    }

    /// Each header as a pair of its name and its value, in order.
    ///
    /// # Errors
    ///
    /// Memory for the list.
    pub fn headers(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        crate::http::listed(self.headers.iter().cloned())
    }
}

/// A request, and the response it was answered or how it went unanswered.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Exchange")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Exchange {
    request: Asked,
    response: Option<Answered>,
    failure: Option<UnansweredKind>,
    unconnected: Option<UnconnectedKind>,
    latency: Option<i64>,
}

#[php_impl]
impl Exchange {
    /// What was asked.
    #[php(getter)]
    pub fn get_request(&self) -> Asked {
        self.request.clone()
    }

    /// What it was answered, or nothing where it went unanswered.
    #[php(getter)]
    pub fn get_response(&self) -> Option<Answered> {
        self.response.clone()
    }

    /// How it went unanswered, or nothing where it was answered.
    #[php(getter)]
    pub fn get_failure(&self) -> Option<UnansweredKind> {
        self.failure
    }

    /// Why no connection was made, where that is how it went unanswered and
    /// the cassette says.
    #[php(getter)]
    pub fn get_unconnected(&self) -> Option<UnconnectedKind> {
        self.unconnected
    }

    /// How long that took, in milliseconds, where it was kept.
    #[php(getter)]
    pub fn get_latency(&self) -> Option<i64> {
        self.latency
    }
}

impl Exchange {
    /// `exchange` as a cassette holds it.
    fn of(exchange: &lunarlight_cassette::Exchange) -> Self {
        let asked = &exchange.request;
        let request = Asked {
            method: asked.method.clone(),
            url: asked.url.clone(),
            headers: asked.headers.clone(),
            body: Body::of(&asked.body),
        };
        let (response, failure) = match &exchange.answer {
            Ok(answered) => {
                let response = Answered {
                    status: i64::from(answered.status),
                    headers: answered.headers.clone(),
                    body: Body::of(&answered.body),
                };
                (Some(response), None)
            }
            Err(kind) => (None, UnansweredKind::of(kind.name())),
        };
        Self {
            request,
            response,
            failure,
            unconnected: exchange
                .unconnected
                .and_then(|why| UnconnectedKind::of(why.name())),
            latency: exchange.latency_ms.map(i64::from),
        }
    }
}

/// Recorded HTTP exchanges, read from the text of a file or handed over by
/// a `Recorder`. What a file holds is the file's to say: one written
/// elsewhere may hold what a recorder here would have scrubbed, which
/// `scrubbed()` takes out.
#[php_class]
#[php(name = "Lunarlight\\Cassette\\Cassette")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Cassette(pub(super) lunarlight_cassette::Cassette);

#[php_impl]
impl Cassette {
    /// The most bytes of a file that are read, unless it is told otherwise:
    /// 16 MiB.
    const MOST_BYTES: i64 = 16 << 20;

    /// The cassette the text of a file, `text`, holds, where that is no
    /// longer than `mostBytes`.
    ///
    /// # Errors
    ///
    /// A `ReadError` where the text is no cassette, and a `ValueError`
    /// where `mostBytes` is below 0.
    #[php(sensitive(text), defaults(mostBytes = 16 << 20))]
    pub fn __construct(text: &str, mostBytes: i64) -> Result<Self, PhpException> {
        let bytes: usize = count(mostBytes, "the bytes of a cassette")?;
        lunarlight_cassette::Cassette::from_json(text, Limits::new().bytes(bytes))
            .map(Self)
            .map_err(ReadError::thrown)
    }

    /// When it was recorded, as RFC 3339 writes an instant, where it says.
    #[php(getter)]
    pub fn get_recorded_at(&self) -> Option<String> {
        self.0.recorded_at.map(|at| at.to_string())
    }

    /// The exchanges it holds, in the order they were recorded.
    pub fn exchanges(&self) -> Vec<Exchange> {
        self.0.exchanges.iter().map(Exchange::of).collect()
    }

    /// The text of its file, as every language writes it.
    ///
    /// # Errors
    ///
    /// A `ReadError` where it is longer than `MOST_BYTES`, which a file read
    /// with a higher limit may be: no file is written that is not read again
    /// without one.
    pub fn written(&self) -> Result<String, PhpException> {
        self.0.to_json().map_err(ReadError::thrown)
    }

    /// The cassette, scrubbed by `scrub`, or by what ships where it is left
    /// out: for one recorded elsewhere, or before these rules.
    ///
    /// # Errors
    ///
    /// A `Refused` where a credential is still in it or the rules make no
    /// redactor, and a `ValueError` where a secret is not UTF-8.
    pub fn scrubbed(&self, scrub: Option<&Scrub>) -> Result<Self, PhpException> {
        let scrubbed = Scrub::made(scrub)?.scrubbed(&self.0);
        scrubbed.map(Self).map_err(Refused::thrown)
    }
}

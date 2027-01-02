//! A collector's endpoint, what is sent to it, and what it answered.

use ext_php_rs::binary::Binary;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use lunarlight_http::{Headers, HttpError, Response, UnansweredKind};
use lunarlight_secret::SecretText;
use lunarlight_trace::Signal;

use super::{ExportError, shown};
use crate::secret::Secret;
use crate::time::{self, Told};
use crate::{calling, failure, number};

/// A collector's address for one signal, how what is sent to it is
/// written, and the headers each request to it carries. The whole address
/// and every header's value are secrets: it shows its encoding and its
/// host alone. One whose address or header is bound to other hosts than the
/// collector's is refused as it is made, in words that name the secret and
/// the host: an export goes to whoever sends it with all it carries.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Endpoint")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Endpoint {
    engine: lunarlight_trace::Endpoint,
}

#[php_impl]
impl Endpoint {
    /// The collector at `url`, the whole address what is held is posted to
    /// as OTLP in JSON.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `url` is no address of HTTP or HTTPS, or is bound
    /// to other hosts.
    pub fn json(url: &Secret) -> Result<Self, PhpException> {
        Self::made(lunarlight_trace::Endpoint::json(whole(url)?))
    }

    /// The collector at `url`, posted to as OTLP in binary protobuf.
    ///
    /// # Errors
    ///
    /// As `json()`.
    pub fn protobuf(url: &Secret) -> Result<Self, PhpException> {
        Self::made(lunarlight_trace::Endpoint::protobuf(whole(url)?))
    }

    /// The collector at `origin`, sent `signal`, `traces`, `metrics` or
    /// `logs`, over gRPC, to the path of its service.
    ///
    /// # Errors
    ///
    /// As `json()`, and a `ValueError` for a signal there is not.
    pub fn grpc(origin: &Secret, signal: &str) -> Result<Self, PhpException> {
        let origin = whole(origin)?;
        let signal = Signal::ALL
            .into_iter()
            .find(|each| each.name() == signal)
            .ok_or_else(|| {
                failure::value_error("the signal is none of traces, metrics and logs")
            })?;
        Self::made(lunarlight_trace::Endpoint::grpc(origin, signal))
    }

    /// The same, each request carrying the header `name` of `value` beside
    /// the others.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a name that is no header's, and a value bound to
    /// other hosts than the collector's.
    pub fn with_header(&self, name: &str, value: &Secret) -> Result<Self, PhpException> {
        let value = value.text().map_err(|_| not_text())?;
        Self::made(self.engine.clone().header(name, value))
    }

    /// How what is sent to it is written: `json`, `protobuf` or `grpc`.
    #[php(getter)]
    pub fn get_encoding(&self) -> &'static str {
        self.engine.encoding().name()
    }

    /// The host its address names, without its port.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.engine.host().to_owned()
    }

    /// What a dump shows of it: its encoding and its host.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        shown(&[
            ("encoding", self.get_encoding().to_owned()),
            ("host", self.get_host()),
        ])
    }
}

impl Endpoint {
    /// The endpoint `engine`, which is refused where its address or a
    /// header is bound to other hosts than the collector's.
    ///
    /// # Errors
    ///
    /// A `ValueError`, in words that name the secret and the host.
    fn made(engine: lunarlight_trace::Endpoint) -> Result<Self, PhpException> {
        if let Some(refusal) = engine.misdirected() {
            return Err(failure::value_error(refusal.to_string()));
        }
        Ok(Self { engine })
    }

    /// The crate's endpoint.
    pub(super) const fn engine(&self) -> &lunarlight_trace::Endpoint {
        &self.engine
    }

    /// The host its address names.
    pub(super) fn host(&self) -> &str {
        self.engine.host()
    }
}

/// `secret` as a whole text, under its name, bound to the hosts it is and
/// expiring when it does.
///
/// # Errors
///
/// A `ValueError` where its value is not UTF-8.
fn whole(secret: &Secret) -> Result<SecretText, PhpException> {
    let text = secret.text().map_err(|_| not_text())?;
    Ok(SecretText::default().and_secret(text))
}

/// That a secret an address or a header is written with is not UTF-8, as
/// no text of HTTP's is.
fn not_text() -> PhpException {
    failure::value_error("a secret held in a text is not UTF-8")
}

/// Records taken from a tracer, a meter or a logger, written as the
/// request that sends them. It shows what and how many it sends, and its
/// host; its address and each header that holds a secret are a `Secret`.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Export")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Export {
    engine: lunarlight_trace::Export,
    host: String,
}

#[php_impl]
impl Export {
    /// The most bytes of a collector's answer that are read.
    const MOST_ANSWER: i64 = 64 << 10;

    /// What it sends: `traces`, `metrics` or `logs`.
    #[php(getter)]
    pub fn get_signal(&self) -> &'static str {
        self.engine.signal().name()
    }

    /// How many records it sends.
    #[php(getter)]
    pub fn get_records(&self) -> i64 {
        number::whole(self.engine.records())
    }

    /// The host it is sent to.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.host.clone()
    }

    /// The method it is sent with.
    #[php(getter)]
    pub fn get_method(&self) -> &'static str {
        self.engine.request().method.as_str()
    }

    /// The most bytes of the answer that are read, or `null` for no bound.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.engine.request().most.map(number::whole)
    }

    /// The whole address it is sent to, bound to the hosts it was.
    pub fn url(&self) -> Secret {
        held(&self.engine.request().url)
    }

    /// Each header, `[$name, $value]`, in order, a value that holds a
    /// secret a `Secret`, under its name and bound to the hosts it was.
    ///
    /// # Errors
    ///
    /// Memory for the arrays.
    pub fn headers(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut list = ZendHashTable::new();
        for (name, value) in &self.engine.request().headers {
            let mut pair = ZendHashTable::new();
            pair.push(name.as_str())?;
            if value.holds_secret() {
                pair.push(object(held(value)))?;
            } else {
                pair.push(value.expose().as_str())?;
            }
            list.push(pair)?;
        }
        Ok(list)
    }

    /// The body it is sent with.
    pub fn body(&self) -> Binary<u8> {
        Binary::from(self.engine.request().body.clone())
    }

    /// What a dump shows of it: what and how many it sends, and its host.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        shown(&[
            ("signal", self.get_signal().to_owned()),
            ("records", self.get_records().to_string()),
            ("host", self.get_host()),
        ])
    }
}

impl Export {
    /// The export `engine`, sent to `host`.
    pub(super) fn of(engine: lunarlight_trace::Export, host: &str) -> Self {
        Self {
            engine,
            host: host.to_owned(),
        }
    }

    /// What an engine `took` of what it holds, sent to `host`, where it
    /// took any.
    pub(super) fn taken(took: Option<lunarlight_trace::Export>, host: &str) -> Option<Self> {
        took.map(|engine| Self::of(engine, host))
    }
}

impl Told {
    /// What `ask` answers of an engine that reads it, once it is told the
    /// time `clock` tells.
    ///
    /// # Errors
    ///
    /// As [`time::told`].
    pub(super) fn asked<T>(
        &self,
        clock: Option<&Zval>,
        ask: impl FnOnce() -> T,
    ) -> Result<T, PhpException> {
        self.set(time::told(clock)?);
        Ok(ask())
    }
}

/// `text`, a whole address or a header's value, as a secret of PHP's: under
/// the name and bound to the hosts of the secrets it holds, as PHP sends
/// the request, and may be led elsewhere.
fn held(text: &SecretText) -> Secret {
    Secret(text.derived(text.expose().as_bytes()))
}

/// `value` as an object of PHP's.
pub(super) fn object<T: ext_php_rs::class::RegisteredClass>(value: T) -> Zval {
    let mut object = ZendClassObject::new(value);
    // The value takes a reference of its own, and the box lets go of the
    // one it held as it drops.
    let mut held = Zval::new();
    held.set_object(object.get_mut_zend_obj());
    held
}

/// What a collector answered a request with, or the way it went
/// unanswered.
#[php_class]
#[php(name = "Lunarlight\\Trace\\Answer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Answer(Answered);

/// What a collector answered, as PHP's client tells it.
enum Answered {
    /// It answered `status`, with `headers` and `body`.
    Response {
        status: i64,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    /// It did not answer, the way `kind` names.
    Unanswered { kind: String },
}

#[php_impl]
impl Answer {
    /// The collector answered `status`, with `headers`, `[$name => $value]`
    /// or `[[$name, $value], …]`, and `body`.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a header that is no name and string.
    pub fn of(
        status: i64,
        headers: Option<&ZendHashTable>,
        body: Option<Binary<u8>>,
    ) -> Result<Self, PhpException> {
        let headers = headers.map(super::headers).transpose()?;
        Ok(Self(Answered::Response {
            status,
            headers: headers.unwrap_or_default(),
            body: body.map(Vec::from).unwrap_or_default(),
        }))
    }

    /// The collector did not answer: `unsendable`, `refused`,
    /// `unconnected`, `broken` or `timed_out`.
    pub fn unanswered(kind: &str) -> Self {
        Self(Answered::Unanswered {
            kind: kind.to_owned(),
        })
    }
}

impl Answered {
    /// What the client answered, as the crate reads it.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a status HTTP has none of, or a way of going
    /// unanswered there is not.
    fn read(&self) -> Result<Result<Response, HttpError>, PhpException> {
        match self {
            Self::Response {
                status,
                headers,
                body,
            } => {
                let status = u16::try_from(*status).map_err(|_| {
                    failure::value_error("a status is a whole number from 0 to 65535")
                })?;
                let headers = Headers::received(headers.iter().cloned());
                Ok(Ok(Response::new(status, headers, body.clone())))
            }
            Self::Unanswered { kind } => {
                let why = UnansweredKind::ALL
                    .into_iter()
                    .find(|why| why.name() == kind)
                    .ok_or_else(|| {
                        failure::value_error(
                            "the way a request went unanswered is none of unsendable, refused, unconnected, broken and timed_out",
                        )
                    })?;
                Ok(Err(unanswered(why)))
            }
        }
    }
}

/// The error of a request that went unanswered `why`.
fn unanswered(why: UnansweredKind) -> HttpError {
    HttpError::new(why, &SecretText::default(), "the host's client answered so")
}

/// What a tracer, a meter and a logger settle an answer through.
pub(super) trait Settles {
    /// Counts what `answer` says came of `records`, and answers how many
    /// the collector took.
    ///
    /// # Errors
    ///
    /// The crate's refusal where they were not taken.
    fn settled(
        &self,
        records: usize,
        answer: &Result<Response, HttpError>,
    ) -> Result<usize, lunarlight_trace::ExportError>;
}

/// Settles the answers of `$class` through the engine it holds, as a
/// tracer, a meter and a logger each do.
macro_rules! settles_through_engine {
    ($class:ty) => {
        impl $crate::trace::export::Settles for $class {
            fn settled(
                &self,
                records: usize,
                answer: &Result<lunarlight_http::Response, lunarlight_http::HttpError>,
            ) -> Result<usize, lunarlight_trace::ExportError> {
                self.engine.settle(records, answer)
            }
        }
    };
}

pub(super) use settles_through_engine;

/// Counts what `answer` says came of `export`, and answers how many records
/// the collector took.
///
/// # Errors
///
/// An `ExportError` where they were not taken, and a `ValueError` for a
/// status or a way of going unanswered there is not.
pub(super) fn settle(
    held: &impl Settles,
    export: &Export,
    answer: &Answer,
) -> Result<usize, PhpException> {
    let answered = answer.0.read()?;
    held.settled(export.engine.records(), &answered)
        .map_err(ExportError::thrown)
}

/// What holds records until they are taken, a batch at a time.
pub(super) trait Queued: Settles {
    /// How many records are held.
    fn waiting(&self) -> usize;

    /// The oldest records held, a batch of them.
    fn taken(&self) -> Option<Export>;
}

/// Sends what `held` holds through `send`, `batch` records at a time,
/// until what it held as it was called is sent, and answers how many
/// records the collector took.
///
/// # Errors
///
/// As [`sent`].
pub(super) fn flush(held: &impl Queued, batch: usize, send: &Zval) -> Result<usize, PhpException> {
    let rounds = held.waiting().div_ceil(batch.max(1));
    sent(held, rounds, &mut || Ok(held.taken()), send)
}

/// Records taken to be sent, which are counted as failed as this drops,
/// unless the collector answered: what was taken is taken for good, and a
/// sender may throw, answer something else, or end the request or the fiber
/// it runs in.
struct Unsettled<'h> {
    held: &'h dyn Settles,
    records: usize,
}

impl Unsettled<'_> {
    /// The collector answered, so what came of them is counted by its
    /// answer, and none is left to count.
    fn answered(mut self) {
        self.records = 0;
    }
}

impl Drop for Unsettled<'_> {
    fn drop(&mut self) {
        let broken = Err(unanswered(UnansweredKind::Broken));
        let _counted = self.held.settled(self.records, &broken);
    }
}

/// Sends what `take` takes through `send`, at most `rounds` times, settling
/// each answer, and answers how many records the collector took. It is one
/// function for a tracer, a logger and a meter alike, taking each as a
/// trait object, so that each way a send ends is run once for all three.
///
/// # Errors
///
/// The first `ExportError`, a `TypeError` where `send` is no callable or
/// answers no `Answer`, and what `send` throws, as it is, once what it was
/// handed is counted as failed.
pub(super) fn sent(
    held: &dyn Settles,
    rounds: usize,
    take: &mut dyn FnMut() -> Result<Option<Export>, PhpException>,
    send: &Zval,
) -> Result<usize, PhpException> {
    let send = ext_php_rs::types::ZendCallable::new(send)
        .map_err(|_| failure::type_error("a callable that sends an Export was expected"))?;
    let mut taken_in_all = 0_usize;
    for _ in 0..rounds {
        let Some(taken) = take()? else {
            break;
        };
        let records = taken.engine.records();
        let unsettled = Unsettled { held, records };
        let answered = calling::call(&send, vec![&object(taken)]);
        let Some(answer) = answered
            .as_ref()
            .ok()
            .and_then(Zval::extract::<ClassRef<Answer>>)
        else {
            return Err(if answered.is_ok() {
                failure::type_error("the sender answered no Answer")
            } else {
                failure::thrown()
            });
        };
        let answer = answer.0.read()?;
        unsettled.answered();
        let settled = held
            .settled(records, &answer)
            .map_err(ExportError::thrown)?;
        taken_in_all = taken_in_all.saturating_add(settled);
    }
    Ok(taken_in_all)
}

//! A collector's endpoint, what is sent to it, and what it answered.

use ext_php_rs::binary::Binary;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_bridge::trace as bridge;
use serde_json::{Value, json};

use super::{called, shown};
use crate::bridged;
use crate::failure;
use crate::lent::Lent;
use crate::secret::Secret;

/// A collector's address for one signal, how what is sent to it is
/// written, and the headers each request to it carries. The whole address
/// and every header's value are secrets: it shows its encoding and its
/// host alone. One whose address or header is bound to other hosts than the
/// collector's is refused as it is made, in words that name the secret and
/// the host: an export goes to whoever sends it with all it carries.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Endpoint")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Endpoint {
    encoding: &'static str,
    signal: Option<String>,
    url: Held,
    headers: Vec<(String, Held)>,
    pub(super) engine: bridge::Endpoint,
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
        Self::made("json", held(url), None, Vec::new())
    }

    /// The collector at `url`, posted to as OTLP in binary protobuf.
    ///
    /// # Errors
    ///
    /// As `json()`.
    pub fn protobuf(url: &Secret) -> Result<Self, PhpException> {
        Self::made("protobuf", held(url), None, Vec::new())
    }

    /// The collector at `origin`, sent `signal`, `traces`, `metrics` or
    /// `logs`, over gRPC, to the path of its service.
    ///
    /// # Errors
    ///
    /// As `json()`, and a `ValueError` for a signal there is not.
    pub fn grpc(origin: &Secret, signal: String) -> Result<Self, PhpException> {
        Self::made("grpc", held(origin), Some(signal), Vec::new())
    }

    /// The same, each request carrying the header `name` of `value` beside
    /// the others.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a name that is no header's, and a value bound to
    /// other hosts than the collector's.
    pub fn with_header(&self, name: String, value: &Secret) -> Result<Self, PhpException> {
        let mut headers = self.headers.clone();
        headers.push((name, held(value)));
        Self::made(
            self.encoding,
            self.url.clone(),
            self.signal.clone(),
            headers,
        )
    }

    /// How what is sent to it is written: `json`, `protobuf` or `grpc`.
    #[php(getter)]
    pub fn get_encoding(&self) -> &'static str {
        self.encoding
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
            ("encoding", self.encoding.to_owned()),
            ("host", self.get_host()),
        ])
    }
}

impl Endpoint {
    fn made(
        encoding: &'static str,
        url: Held,
        signal: Option<String>,
        headers: Vec<(String, Held)>,
    ) -> Result<Self, PhpException> {
        let mut lent = Lent::default();
        let place = lent.hand(url.clone());
        let named: Vec<Value> = headers
            .iter()
            .map(|(name, value)| json!([name, lent.hand(value.clone())]))
            .collect();
        let mut given =
            json!({ "encoding": encoding, "url": [{ "secret": place }], "headers": named });
        if let (Some(signal), Value::Object(fields)) = (&signal, &mut given) {
            fields.insert("signal".to_owned(), json!(signal));
        }
        let engine = called(bridge::Endpoint::new(&given.to_string(), &lent.all()))?;
        Ok(Self {
            encoding,
            signal,
            url,
            headers,
            engine,
        })
    }
}

/// A secret of PHP's, as the bridge holds one, bound to the hosts it is.
fn held(secret: &Secret) -> Held {
    Held::from(secret.0.clone())
}

/// Records taken from a tracer, a meter or a logger, written as the
/// request that sends them. It shows what and how many it sends, and its
/// host; its address and each header that holds a secret are a `Secret`.
#[php_class]
#[php(name = "Lunarlight\\Native\\Trace\\Export")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Export {
    pub(super) engine: bridge::Export,
    request: Value,
}

#[php_impl]
impl Export {
    /// The most bytes of a collector's answer that are read.
    const MOST_ANSWER: i64 = 64 << 10;

    /// What it sends: `traces`, `metrics` or `logs`.
    #[php(getter)]
    pub fn get_signal(&self) -> &'static str {
        self.engine.signal()
    }

    /// How many records it sends.
    #[php(getter)]
    pub fn get_records(&self) -> usize {
        self.engine.records()
    }

    /// The host it is sent to.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.engine.host().to_owned()
    }

    /// The method it is sent with.
    #[php(getter)]
    pub fn get_method(&self) -> String {
        self.text("method").unwrap_or_default()
    }

    /// The most bytes of the answer that are read, or `null` for no bound.
    #[php(getter)]
    pub fn get_most(&self) -> Option<i64> {
        self.request.get("most").and_then(Value::as_i64)
    }

    /// The whole address it is sent to, bound to the hosts it was.
    pub fn url(&self) -> Secret {
        self.secret(self.request.get("url"))
    }

    /// Each header, `[$name, $value]`, in order, a value that holds a
    /// secret a `Secret`, under its name and bound to the hosts it was.
    ///
    /// # Errors
    ///
    /// Memory for the arrays.
    pub fn headers(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut list = ZendHashTable::new();
        let headers = self.request.get("headers").and_then(Value::as_array);
        let pairs = headers.into_iter().flatten();
        for (name, value) in pairs.filter_map(|header| Some((header.get(0)?, header.get(1)?))) {
            let mut pair = ZendHashTable::new();
            pair.push(name.as_str().unwrap_or_default())?;
            match value.as_str() {
                Some(plain) => pair.push(plain)?,
                None => pair.push(object(self.secret(Some(value))))?,
            }
            list.push(pair)?;
        }
        Ok(list)
    }

    /// The body it is sent with.
    pub fn body(&self) -> Binary<u8> {
        Binary::from(self.engine.body().to_vec())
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
    /// The export `engine`, its request read.
    ///
    /// # Errors
    ///
    /// An `Error` where its request is not JSON, which the bridge never
    /// writes.
    pub(super) fn of(engine: bridge::Export) -> Result<Self, PhpException> {
        let request = bridged::typed(engine.request())?;
        Ok(Self { engine, request })
    }

    fn text(&self, name: &str) -> Option<String> {
        self.request
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
    }

    /// The secret `written` names by its place, `[{ "secret": 0 }]`, as the
    /// bridge writes each text that holds one, under its name and bound to
    /// the hosts it was: PHP sends the request, and may be led elsewhere.
    fn secret(&self, written: Option<&Value>) -> Secret {
        let place = written
            .and_then(|pieces| pieces.get(0)?.get("secret")?.as_u64())
            .and_then(|place| usize::try_from(place).ok());
        let held = place.and_then(|place| self.engine.secrets().get(place));
        // The bridge names no place it holds nothing at, and one it did would
        // be shown as a secret all the same.
        let nothing = Secret::made(&[], None);
        held.map_or(nothing, |held| Secret(held.clone().into()))
    }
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
#[php(name = "Lunarlight\\Native\\Trace\\Answer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Answer {
    written: Value,
    body: Vec<u8>,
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
        let headers: Value = match headers {
            Some(headers) => bridged::typed(super::headers(headers)?)?,
            None => json!([]),
        };
        Ok(Self {
            written: json!({ "status": status, "headers": headers }),
            body: body.map(Vec::from).unwrap_or_default(),
        })
    }

    /// The collector did not answer: `unsendable`, `refused`,
    /// `unconnected`, `broken` or `timed_out`.
    pub fn unanswered(kind: &str) -> Self {
        Self {
            written: json!({ "unanswered": kind }),
            body: Vec::new(),
        }
    }
}

/// What a tracer, a meter and a logger settle an answer through.
pub(super) trait Settles {
    /// Counts what `answer` says came of `records`, and answers how many
    /// the collector took.
    ///
    /// # Errors
    ///
    /// The bridge's failure where they were not taken, boxed: a failure
    /// is as large as an error returned by value may be.
    fn settled(
        &self,
        records: usize,
        answer: &str,
        body: &[u8],
    ) -> Result<usize, Box<lunarlight_bridge::Failure>>;
}

/// Settles the answers of `$class` through the engine it holds, as a
/// tracer, a meter and a logger each do.
macro_rules! settles_through_engine {
    ($class:ty) => {
        impl $crate::trace::export::Settles for $class {
            fn settled(
                &self,
                records: usize,
                answer: &str,
                body: &[u8],
            ) -> Result<usize, Box<lunarlight_bridge::Failure>> {
                self.engine.settle(records, answer, body).map_err(Box::new)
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
/// way of going unanswered there is not.
pub(super) fn settle(
    held: &impl Settles,
    export: &Export,
    answer: &Answer,
) -> Result<usize, PhpException> {
    let settled = held.settled(
        export.get_records(),
        &answer.written.to_string(),
        &answer.body,
    );
    called(settled.map_err(|failure| *failure))
}

/// What holds records until they are taken, a batch at a time.
pub(super) trait Queued: Settles {
    /// How many records are held.
    fn waiting(&self) -> usize;

    /// The oldest records held, a batch of them.
    ///
    /// # Errors
    ///
    /// As the `take()` of what holds them.
    fn taken(&self) -> Result<Option<Export>, PhpException>;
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
    sent(held, rounds, &mut || held.taken(), send)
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
    let mut taken_in_all = 0;
    for _ in 0..rounds {
        let Some(taken) = take()? else {
            break;
        };
        let records = taken.get_records();
        let answered = send.try_call(vec![&object(taken)]);
        let Some(answer) = answered
            .as_ref()
            .ok()
            .and_then(Zval::extract::<ClassRef<Answer>>)
        else {
            // What was taken is taken for good: it is counted as failed.
            let broken = json!({ "unanswered": "broken" }).to_string();
            let _counted = held.settled(records, &broken, &[]);
            return Err(if answered.is_ok() {
                failure::type_error("the sender answered no Answer")
            } else {
                failure::thrown()
            });
        };
        let settled = held.settled(records, &answer.written.to_string(), &answer.body);
        taken_in_all += called(settled.map_err(|failure| *failure))?;
    }
    Ok(taken_in_all)
}

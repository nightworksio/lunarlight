//! A collector's endpoint, and what is sent to it.

use std::fmt;

use lunarlight_secret::SecretText;
use lunarlight_trace::{Encoding, Signal};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;
use crate::secret::{Secret, Written, misdirected, text, whole};

/// A collector's address for one signal, how what is sent to it is
/// written, and the headers each request to it carries. Its address and
/// its headers are secrets: it shows its encoding and its host alone.
#[derive(Clone)]
pub struct Endpoint {
    pub(super) endpoint: lunarlight_trace::Endpoint,
}

/// An endpoint, as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Given {
    encoding: String,
    #[serde(default, deserialize_with = "never_null")]
    signal: Option<String>,
    url: Written,
    #[serde(default)]
    headers: Vec<(String, usize)>,
}

impl Endpoint {
    /// The endpoint `given` writes, as JSON:
    ///
    /// ```text
    /// { "encoding": "protobuf", "url": [{ "secret": 0 }], "headers": [["authorization", 1]] }
    /// ```
    ///
    /// `encoding` is `json`, `protobuf` or `grpc`, which names the `signal`
    /// it sends, `traces`, `metrics` or `logs`, beside it, as its path is
    /// the signal's. `url` is the whole address, which over gRPC is the
    /// collector's origin, as a text a secret's handle is a piece of, and
    /// each header's value is the secret at its place in `secrets`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where `given` is not JSON of that
    /// shape, names an encoding or a signal there is not, or a secret the
    /// call was not handed, or one that is not UTF-8; and of kind
    /// `misdirected`, whose detail says which secret, where one of them is
    /// bound to other hosts than the collector's. The host sends each export
    /// itself, so an endpoint nothing may be sent to is refused as it is made.
    pub fn new(given: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let given: Given = read(given)?;
        let encoding = Encoding::ALL
            .into_iter()
            .find(|encoding| encoding.name() == given.encoding)
            .ok_or_else(|| {
                Failure::new(
                    Failure::REQUEST,
                    "the encoding is none of json, protobuf and grpc",
                )
            })?;
        let url = text(given.url, secrets)?;
        let mut endpoint = match (encoding, given.signal) {
            (Encoding::Grpc, Some(signal)) => {
                lunarlight_trace::Endpoint::grpc(url, self::signal(&signal)?)
            }
            (Encoding::Json, None) => lunarlight_trace::Endpoint::json(url),
            (Encoding::Protobuf, None) => lunarlight_trace::Endpoint::protobuf(url),
            _ => {
                return Err(Failure::new(
                    Failure::REQUEST,
                    "an endpoint names the signal it sends over grpc alone",
                ));
            }
        };
        for (name, place) in given.headers {
            endpoint = endpoint.header(&name, whole(secrets, place)?);
        }
        if let Some(refusal) = endpoint.misdirected() {
            return Err(misdirected(&refusal));
        }
        Ok(Self { endpoint })
    }

    /// The host its address names, without its port: the one part of it
    /// that is shown.
    #[must_use]
    pub fn host(&self) -> &str {
        self.endpoint.host()
    }
}

/// Its encoding and its host alone.
impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.endpoint, f)
    }
}

/// The signal `name` names.
fn signal(name: &str) -> Result<Signal, Failure> {
    Signal::ALL
        .into_iter()
        .find(|signal| signal.name() == name)
        .ok_or_else(|| {
            Failure::new(
                Failure::REQUEST,
                "the signal is none of traces, metrics and logs",
            )
        })
}

/// Records taken from a tracer, a logger or a meter, written as the
/// request that sends them, its address and headers the handles they were
/// handed in as. It shows what and how many it sends, and its host.
pub struct Export {
    engine: lunarlight_trace::Export,
    host: String,
    request: Json,
    secrets: Vec<Secret>,
}

impl Export {
    /// The export the engine took, sent to `host`, its address and each
    /// header's value that holds a secret a handle of its own.
    pub(super) fn of(export: lunarlight_trace::Export, host: &str) -> Self {
        let request = export.request();
        let mut secrets = Vec::new();
        let mut held = |value: &SecretText| -> Json {
            if value.holds_secret() {
                let place = secrets.len();
                secrets.push(Secret::of_whole(value));
                json!([{ "secret": place }])
            } else {
                json!(value.expose().as_str())
            }
        };
        let url = held(&request.url);
        let headers: Vec<Json> = request
            .headers
            .iter()
            .map(|(name, value)| json!([name, held(value)]))
            .collect();
        let request = json!({
            "method": request.method.as_str(),
            "url": url,
            "headers": headers,
            "most": request.most,
        });
        Self {
            engine: export,
            host: host.to_owned(),
            request,
            secrets,
        }
    }

    /// What it sends: `traces`, `metrics` or `logs`.
    #[must_use]
    pub const fn signal(&self) -> &'static str {
        self.engine.signal().name()
    }

    /// How many records it sends: spans, data points or log records.
    #[must_use]
    pub const fn records(&self) -> usize {
        self.engine.records()
    }

    /// The request that sends them, as JSON, as the module's doc writes it.
    #[must_use]
    pub fn request(&self) -> String {
        written(&self.request)
    }

    /// The secrets the request names by their place, each under its name and
    /// bound to the hosts it was: whoever sends the request may be led
    /// elsewhere by its answer.
    #[must_use]
    pub fn secrets(&self) -> &[Secret] {
        &self.secrets
    }

    /// The body the request sends.
    #[must_use]
    pub fn body(&self) -> &[u8] {
        &self.engine.request().body
    }

    /// The host it is sent to.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }
}

/// What and how many it sends, and its host, as the engine's export shows
/// them: its address and its headers may each carry a credential.
impl fmt::Debug for Export {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.engine, f)
    }
}

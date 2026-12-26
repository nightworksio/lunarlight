//! The `security/`, `quota/` and `retirement/` cases: what a server
//! writes of an answer beside its body, as the head of `vectors.rs`
//! describes them.

use std::time::Duration;

use lunarlight_http::csp::{Csp, Directive, Nonce, Source};
use lunarlight_http::quota::{self, Policy, Standing};
use lunarlight_http::{HostName, Referrer, Retirement, SecurityHeaders, SecurityPart};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The security headers a case writes, and the answer they are written of.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Security {
    csp: Option<Vec<(String, Vec<Written>)>>,
    hsts: Option<Hsts>,
    referrer: Option<String>,
    framing: Option<Vec<Written>>,
    without: Option<Vec<String>>,
    nonce: Option<String>,
    encrypted: bool,
}

/// How long a host is asked for over TLS alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Hsts {
    max_age: u64,
    subdomains: bool,
}

/// A source of a policy, as a case writes it.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Word(String),
    Of(Of),
}

/// A source that names something.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Of {
    host: Option<String>,
    port: Option<u16>,
    under: Option<String>,
    sha256: Option<String>,
}

/// A limit, by what it allows or what is left of it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Limit {
    name: String,
    count: u64,
    window: Option<u64>,
}

/// A route that is going.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Going {
    since: String,
    sunset: Option<String>,
    successor: Option<String>,
    documentation: Option<String>,
}

/// The answer to a vector below `security/`, `quota/` or `retirement/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    if case.starts_with("security/write/") {
        return write(input.security.as_ref().expect("the vector names headers"));
    }
    if case.starts_with("retirement/write/") {
        return retirement(input.retirement.as_ref().expect("the vector names a route"));
    }
    let limits = input.limits.as_deref();
    quotas(case, limits.expect("the vector names limits"))
}

/// The bytes the hexadecimal `text` writes.
fn bytes<const N: usize>(text: &str) -> [u8; N] {
    let read = lunarlight_encoding::decode_hex(text).expect("the vector writes hexadecimal");
    read.try_into().expect("the vector writes as many bytes")
}

/// The one of `every` that `named` names `wanted`.
fn named<T: Copy>(every: &[T], name: impl Fn(T) -> &'static str, wanted: &str) -> T {
    let found = every.iter().copied().find(|one| name(*one) == wanted);
    found.unwrap_or_else(|| panic!("{wanted} is no name the crate has"))
}

/// The host name `text`.
fn host(text: &str) -> HostName {
    HostName::new(text).expect("the vector names a host")
}

impl Written {
    /// The source it writes.
    fn source(&self) -> Source {
        match self {
            Self::Word(word) => match word.as_str() {
                "self" => Source::SelfOnly,
                "https" => Source::Https,
                "data" => Source::Data,
                "blob" => Source::Blob,
                "nonce" => Source::Nonce,
                "strict-dynamic" => Source::StrictDynamic,
                "wasm-unsafe-eval" => Source::WasmUnsafeEval,
                "unsafe-inline" => Source::UnsafeInline,
                "unsafe-eval" => Source::UnsafeEval,
                other => panic!("{other} is no source"),
            },
            Self::Of(of) => match (&of.host, of.port, &of.under, &of.sha256) {
                (Some(name), None, None, None) => Source::Host(host(name)),
                (Some(name), Some(port), None, None) => Source::HostAt(host(name), port),
                (None, None, Some(name), None) => Source::Under(host(name)),
                (None, None, None, Some(digest)) => Source::Sha256(bytes(digest)),
                _ => panic!("a source names one thing"),
            },
        }
    }
}

/// `headers` framed as `framing` says: by nobody where it is empty, by the
/// page's own origin where it is `self`, and by its hosts otherwise.
fn framed(headers: SecurityHeaders, framing: &[Written]) -> SecurityHeaders {
    match framing {
        [] => headers.framed_by_nobody(),
        [Written::Word(word)] if word == "self" => headers.framed_by_own_pages(),
        hosts => headers.framed_by(hosts.iter().map(|written| match written {
            Written::Of(Of {
                host: Some(name), ..
            }) => host(name),
            _ => panic!("a page is framed by hosts"),
        })),
    }
}

/// The answer to a vector below `security/write/`.
fn write(input: &Security) -> Json {
    let directives = [
        Directive::DefaultSrc,
        Directive::ScriptSrc,
        Directive::StyleSrc,
        Directive::ImgSrc,
        Directive::FontSrc,
        Directive::ConnectSrc,
        Directive::MediaSrc,
        Directive::ObjectSrc,
        Directive::FrameSrc,
        Directive::WorkerSrc,
        Directive::ManifestSrc,
        Directive::BaseUri,
        Directive::FormAction,
    ];
    let parts = [
        SecurityPart::Csp,
        SecurityPart::Hsts,
        SecurityPart::Nosniff,
        SecurityPart::Referrer,
        SecurityPart::Framing,
    ];
    let referrers = [
        Referrer::NoReferrer,
        Referrer::SameOrigin,
        Referrer::StrictOrigin,
        Referrer::StrictOriginWhenCrossOrigin,
    ];
    let mut headers = SecurityHeaders::strict();
    if let Some(policy) = &input.csp {
        headers = headers.csp(policy.iter().fold(Csp::new(), |held, (name, sources)| {
            let directive = named(&directives, Directive::name, name);
            held.set(directive, sources.iter().map(Written::source))
        }));
    }
    if let Some(Hsts {
        max_age,
        subdomains,
    }) = input.hsts
    {
        let max_age = Duration::from_secs(max_age);
        headers = if subdomains {
            headers.hsts_with_subdomains(max_age)
        } else {
            headers.hsts(max_age)
        };
    }
    if let Some(referrer) = &input.referrer {
        headers = headers.referrer(named(&referrers, Referrer::name, referrer));
    }
    if let Some(framing) = &input.framing {
        headers = framed(headers, framing);
    }
    for part in input.without.iter().flatten() {
        headers = headers.without(named(&parts, SecurityPart::name, part));
    }
    let nonce = input.nonce.as_deref().map(|drawn| Nonce::of(bytes(drawn)));
    json!({ "ok": headers.write(nonce.as_ref(), input.encrypted) })
}

/// The answer to a vector below `quota/`.
fn quotas(case: &str, limits: &[Limit]) -> Json {
    let field = if case.starts_with("quota/policy/") {
        let policies: Vec<Policy> = limits
            .iter()
            .map(|limit| {
                let policy = Policy::new(&limit.name, limit.count);
                match limit.window {
                    Some(window) => policy.window(Duration::from_millis(window)),
                    None => policy,
                }
            })
            .collect();
        quota::policies(&policies)
    } else {
        assert!(
            case.starts_with("quota/standing/"),
            "{case} is no kind of case this runner knows"
        );
        let standings: Vec<Standing> = limits
            .iter()
            .map(|limit| {
                let standing = Standing::new(&limit.name, limit.count);
                match limit.window {
                    Some(window) => standing.window(Duration::from_millis(window)),
                    None => standing,
                }
            })
            .collect();
        quota::standings(&standings)
    };
    json!({ "ok": field })
}

/// The answer to a vector below `retirement/write/`.
fn retirement(going: &Going) -> Json {
    let mut read = Retirement::read(&going.since, going.sunset.as_deref());
    if let Some(target) = &going.successor {
        read = read.and_then(|route| route.followed_by(target));
    }
    if let Some(target) = &going.documentation {
        read = read.and_then(|route| route.explained_at(target));
    }
    match read {
        Ok(route) => json!({ "ok": route.write() }),
        Err(error) => json!({ "error": error.kind() }),
    }
}

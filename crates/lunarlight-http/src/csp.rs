//! A Content-Security-Policy (CSP Level 3), written from typed parts: what
//! a browser may load into a page, and run in it.
//!
//! A policy is one header value in which a `;` ends a directive and a `,`
//! ends the policy, so a text put into one as it is could end a directive
//! and begin another. No text is put into one here. A directive is one of a
//! [`Directive`]'s names, and a source is a keyword, a scheme, a host that a
//! [`HostName`] holds, a digest or a [`Nonce`], none of which holds either
//! character. A name a policy writes, of a report group or of a Trusted
//! Types policy, is held to its grammar, which has neither.
//!
//! Beside what may be loaded, a policy may say that a page asks for what it
//! names over plain HTTP over TLS instead (`upgrade-insecure-requests`),
//! that a script hands the DOM no text but through a Trusted Types policy
//! (`require-trusted-types-for`), which policies a page may make
//! (`trusted-types`), and where a browser reports what it refused
//! (`report-to`).
//!
//! ```
//! use lunarlight_http::HostName;
//! use lunarlight_http::csp::{Csp, Directive, Nonce, Source};
//!
//! let policy = Csp::strict()
//!     .set(Directive::ImgSrc, [Source::SelfOnly, Source::Data])
//!     .set(Directive::ConnectSrc, [Source::Host(HostName::new("api.example").unwrap())]);
//! let nonce = Nonce::of([0; 16]);
//! assert_eq!(
//!     policy.write(Some(&nonce)),
//!     "default-src 'self'; \
//!      script-src 'self' 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='; \
//!      style-src 'self' 'nonce-AAAAAAAAAAAAAAAAAAAAAA=='; \
//!      object-src 'none'; base-uri 'none'; form-action 'self'; \
//!      img-src 'self' data:; connect-src api.example",
//! );
//! ```

use std::fmt;

use lunarlight_encoding::encode_base64;
use lunarlight_secret::REDACTED;

use crate::host::HostName;
use crate::messages;
use crate::structured::is_key;

/// What a directive with no source is written with: nothing is let in.
pub(crate) const NONE: &str = "'none'";

/// What stands between two directives of a policy.
pub(crate) const BETWEEN: &str = "; ";

/// What a directive of a policy says the sources of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Directive {
    /// `default-src`: each kind of thing loaded that no other directive
    /// names.
    DefaultSrc,
    /// `script-src`: scripts, inline ones among them.
    ScriptSrc,
    /// `style-src`: styles, inline ones among them.
    StyleSrc,
    /// `img-src`: images.
    ImgSrc,
    /// `font-src`: fonts.
    FontSrc,
    /// `connect-src`: what a script may send a request to, or open a
    /// stream or a WebSocket to.
    ConnectSrc,
    /// `media-src`: sound and film.
    MediaSrc,
    /// `object-src`: plugins.
    ObjectSrc,
    /// `frame-src`: pages framed in this one.
    FrameSrc,
    /// `worker-src`: workers.
    WorkerSrc,
    /// `manifest-src`: an application's manifest.
    ManifestSrc,
    /// `base-uri`: what a `<base>` may name, which every relative link of
    /// the page is read against. No other directive stands in for it.
    BaseUri,
    /// `form-action`: where a form may be sent, a redirect after it among
    /// it. No other directive stands in for it.
    FormAction,
    /// `frame-ancestors`: the pages that may frame this one, by `'self'`,
    /// a scheme or a host; no other source means anything in it, and no
    /// other directive stands in for it.
    /// [`SecurityHeaders`](crate::SecurityHeaders) writes it from its own
    /// choice of who may frame a page, with `X-Frame-Options` beside it,
    /// in place of the policy's own, where that choice is made.
    FrameAncestors,
}

impl Directive {
    /// The directive's name, as a policy writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DefaultSrc => "default-src",
            Self::ScriptSrc => "script-src",
            Self::StyleSrc => "style-src",
            Self::ImgSrc => "img-src",
            Self::FontSrc => "font-src",
            Self::ConnectSrc => "connect-src",
            Self::MediaSrc => "media-src",
            Self::ObjectSrc => "object-src",
            Self::FrameSrc => "frame-src",
            Self::WorkerSrc => "worker-src",
            Self::ManifestSrc => "manifest-src",
            Self::BaseUri => "base-uri",
            Self::FormAction => "form-action",
            Self::FrameAncestors => "frame-ancestors",
        }
    }
}

/// Where something a directive names may come from.
///
/// A host is written with no scheme, so a browser takes it over the scheme
/// the page came by, or over TLS where the page came by plain HTTP.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Source {
    /// `'self'`: the page's own origin.
    SelfOnly,
    /// `https:`: any host, over TLS.
    Https,
    /// `data:`: what a URL holds in itself, such as a small image.
    Data,
    /// `blob:`: what the page made.
    Blob,
    /// A host, at the port its scheme names.
    Host(HostName),
    /// A host, at a port.
    HostAt(HostName, u16),
    /// Every host under a name, and not the name itself: `*.example.com`.
    Under(HostName),
    /// Whatever carries the answer's nonce: a script or a style the page's
    /// writer marked with it, and none another put into the page. It is
    /// left out of an answer that has no nonce.
    Nonce,
    /// An inline script or style whose text has this SHA-256 digest: one a
    /// page that is kept, and so has no nonce, may hold.
    Sha256([u8; 32]),
    /// The same, by its SHA-384 digest, which a subresource's integrity is
    /// often written in.
    Sha384([u8; 48]),
    /// The same, by its SHA-512 digest.
    Sha512([u8; 64]),
    /// `'strict-dynamic'`: what a script that was let in loads itself, the
    /// hosts and `'self'` beside it passed over.
    StrictDynamic,
    /// `'wasm-unsafe-eval'`: WebAssembly compiled by a script.
    WasmUnsafeEval,
    /// `'unsafe-inline'`: any inline script or style, whoever put it in the
    /// page. A browser passes it over beside a nonce or a digest.
    UnsafeInline,
    /// `'unsafe-eval'`: a text run as a script.
    UnsafeEval,
}

impl Source {
    /// The source as a policy writes it, with `nonce`; none for a nonce
    /// the answer does not have.
    fn written(&self, nonce: Option<&Nonce>) -> Option<String> {
        Some(match self {
            Self::SelfOnly => "'self'".to_owned(),
            Self::Https => "https:".to_owned(),
            Self::Data => "data:".to_owned(),
            Self::Blob => "blob:".to_owned(),
            Self::Host(host) => host.folded(),
            Self::HostAt(host, port) => format!("{}:{port}", host.folded()),
            Self::Under(host) => format!("*.{}", host.folded()),
            Self::Nonce => format!("'nonce-{}'", nonce?.as_str()),
            Self::Sha256(digest) => format!("'sha256-{}'", encode_base64(digest)),
            Self::Sha384(digest) => format!("'sha384-{}'", encode_base64(digest)),
            Self::Sha512(digest) => format!("'sha512-{}'", encode_base64(digest)),
            Self::StrictDynamic => "'strict-dynamic'".to_owned(),
            Self::WasmUnsafeEval => "'wasm-unsafe-eval'".to_owned(),
            Self::UnsafeInline => "'unsafe-inline'".to_owned(),
            Self::UnsafeEval => "'unsafe-eval'".to_owned(),
        })
    }
}

/// A nonce: a number used once, which marks the scripts and the styles the
/// writer of a page put in it, and which no one who wrote only a part of
/// the page can know.
///
/// It is made of 16 bytes the caller draws anew for each answer. A page
/// that is kept and answered again carries the same one each time, so
/// whoever read it once may write a script with it: an answer that carries
/// one is never kept. Its `Debug` is a redaction, and it is read with
/// [`as_str`](Self::as_str), for the page.
#[derive(Clone, PartialEq, Eq)]
pub struct Nonce(String);

impl Nonce {
    /// The nonce of `drawn`, 128 random bits, written in base64.
    #[must_use]
    pub fn of(drawn: [u8; 16]) -> Self {
        Self(encode_base64(&drawn))
    }

    /// The nonce as the page writes it, in the `nonce` of a `<script>` or a
    /// `<style>`: letters, digits, `+`, `/` and `=`, so it is written into
    /// an attribute as it is.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Its redaction: a nonce read in a log while its page is open lets a
/// script into that page.
impl fmt::Debug for Nonce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Nonce({REDACTED})")
    }
}

/// A name a policy or a security header was given that its grammar does
/// not hold: one that is empty, or holds a character that could end what
/// it stands in. It holds no name: it is the caller's mistake, and says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NameError;

impl NameError {
    /// The kind's name, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "name"
    }
}

lunarlight_said::says!(NameError => messages::name_refused());

impl std::error::Error for NameError {}

/// `name`, where it is a key of a structured field: what a report group and
/// a browser's feature are each named by.
///
/// # Errors
///
/// [`NameError`] where it is no key.
pub(crate) fn key(name: &str) -> Result<String, NameError> {
    if is_key(name) {
        Ok(name.to_owned())
    } else {
        Err(NameError)
    }
}

/// The name of a group of endpoints a browser reports to (the Reporting
/// API), as `Reporting-Endpoints` names it and `report-to` reads it: a key
/// of a structured field, a lower-case letter or `*`, then lower-case
/// letters, digits, `_`, `-`, `.` and `*`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReportGroup(String);

impl ReportGroup {
    /// `name` as a report group's name.
    ///
    /// # Errors
    ///
    /// [`NameError`] where it is no key.
    pub fn new(name: &str) -> Result<Self, NameError> {
        key(name).map(Self)
    }

    /// The name, as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The name of a Trusted Types policy a page may make: letters, digits,
/// `-`, `#`, `=`, `_`, `/`, `@`, `.` and `%`, at least one, as the
/// `trusted-types` directive reads it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct PolicyName(String);

impl PolicyName {
    /// `name` as a Trusted Types policy's name.
    ///
    /// # Errors
    ///
    /// [`NameError`] where it is empty or holds any other character.
    pub fn new(name: &str) -> Result<Self, NameError> {
        let held = name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-#=_/@.%".contains(&byte));
        if held && !name.is_empty() {
            Ok(Self(name.to_owned()))
        } else {
            Err(NameError)
        }
    }

    /// The name, as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A Content-Security-Policy: each directive once, with its sources, in
/// the order they were first set, and after them what a page asks over
/// TLS, its Trusted Types and where it reports, each where it is said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Csp {
    directives: Vec<(Directive, Vec<Source>)>,
    upgrading: bool,
    requiring_trusted_types: bool,
    trusted_types: Option<Vec<PolicyName>>,
    reporting: Option<ReportGroup>,
}

impl Csp {
    /// A policy with no directive, which holds a page to nothing.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            directives: Vec::new(),
            upgrading: false,
            requiring_trusted_types: false,
            trusted_types: None,
            reporting: None,
        }
    }

    /// The policy of a page that loads what is its own: everything from its
    /// own origin, a script and a style inline only with the answer's nonce,
    /// no plugin, no `<base>`, and its forms sent to its own origin.
    #[must_use]
    pub fn strict() -> Self {
        Self::new()
            .set(Directive::DefaultSrc, [Source::SelfOnly])
            .set(Directive::ScriptSrc, [Source::SelfOnly, Source::Nonce])
            .set(Directive::StyleSrc, [Source::SelfOnly, Source::Nonce])
            .set(Directive::ObjectSrc, [])
            .set(Directive::BaseUri, [])
            .set(Directive::FormAction, [Source::SelfOnly])
    }

    /// The same, `directive` letting in `sources` and nothing else, in
    /// place of what it let in before: nothing at all, `'none'`, where
    /// there are none.
    #[must_use]
    pub fn set(mut self, directive: Directive, sources: impl IntoIterator<Item = Source>) -> Self {
        let sources = sources.into_iter().collect();
        match self
            .directives
            .iter_mut()
            .find(|(held, _)| *held == directive)
        {
            Some((_, held)) => *held = sources,
            None => self.directives.push((directive, sources)),
        }
        self
    }

    /// The same, without `directive`: what it held is then held by
    /// `default-src`, but a `<base>`, a form and who may frame a page,
    /// which nothing holds.
    #[must_use]
    pub fn without(mut self, directive: Directive) -> Self {
        self.directives.retain(|(held, _)| *held != directive);
        self
    }

    /// The same, a page asking for what it names over plain HTTP over TLS
    /// instead, as `upgrade-insecure-requests` says: for a site moved to
    /// TLS whose pages still name `http://` addresses of its own.
    #[must_use]
    pub const fn upgrading_insecure_requests(mut self) -> Self {
        self.upgrading = true;
        self
    }

    /// The same, a script handing the DOM no text where it would run as
    /// HTML or as a script but through a Trusted Types policy, as
    /// `require-trusted-types-for 'script'` says.
    #[must_use]
    pub const fn requiring_trusted_types(mut self) -> Self {
        self.requiring_trusted_types = true;
        self
    }

    /// The same, a page making the Trusted Types policies of `names`
    /// alone, each once, as `trusted-types` says: none at all, `'none'`,
    /// where there are none. A page that makes one of them twice is
    /// refused the second.
    #[must_use]
    pub fn trusted_types(mut self, names: impl IntoIterator<Item = PolicyName>) -> Self {
        self.trusted_types = Some(names.into_iter().collect());
        self
    }

    /// The same, a browser reporting what the policy refused to the group
    /// `group`, which `Reporting-Endpoints` names the address of, as
    /// [`SecurityHeaders::reporting_to`](crate::SecurityHeaders::reporting_to)
    /// writes it.
    #[must_use]
    pub fn report_to(mut self, group: ReportGroup) -> Self {
        self.reporting = Some(group);
        self
    }

    /// The policy as its header's value, with `nonce` where the answer has
    /// one: each directive and its sources, `; ` between two, and after
    /// them what the page asks over TLS, its Trusted Types and where it
    /// reports. It is empty where the policy says nothing.
    ///
    /// A directive whose one source was a nonce the answer does not have
    /// lets in nothing.
    #[must_use]
    pub fn write(&self, nonce: Option<&Nonce>) -> String {
        self.written(nonce, None)
    }

    /// The policy as [`write`](Self::write) writes it, without the
    /// directive `left`, which the caller writes itself.
    pub(crate) fn written(&self, nonce: Option<&Nonce>, left: Option<Directive>) -> String {
        let mut written: Vec<String> = self
            .directives
            .iter()
            .filter(|(directive, _)| Some(*directive) != left)
            .map(|(directive, sources)| {
                let sources = sources.iter().filter_map(|source| source.written(nonce));
                listed(directive.name(), sources)
            })
            .collect();
        if self.upgrading {
            written.push("upgrade-insecure-requests".to_owned());
        }
        if self.requiring_trusted_types {
            written.push("require-trusted-types-for 'script'".to_owned());
        }
        if let Some(names) = &self.trusted_types {
            let names = names.iter().map(|name| name.as_str().to_owned());
            written.push(listed("trusted-types", names));
        }
        if let Some(group) = &self.reporting {
            written.push(format!("report-to {}", group.as_str()));
        }
        written.join(BETWEEN)
    }
}

/// The directive `name` of `sources`, a space before each, or of `'none'`
/// where there are none.
pub(crate) fn listed(name: &str, sources: impl IntoIterator<Item = String>) -> String {
    let sources: Vec<String> = sources.into_iter().collect();
    if sources.is_empty() {
        format!("{name} {NONE}")
    } else {
        format!("{name} {}", sources.join(" "))
    }
}

#[cfg(test)]
mod tests;

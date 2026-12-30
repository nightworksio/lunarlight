//! `Lunarlight\Http\Csp`: a Content-Security-Policy written from typed
//! parts, `CspDirective`, `CspSource` and the answer's `Nonce`, so that no
//! text ends a directive, with what a page asks over TLS, its Trusted Types
//! and where it reports, each name held to its grammar.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_http::csp;

use super::refusal::kinds;
use super::{HostName, held};
use crate::thrown::made_by_factories;
use crate::{failure, number};

kinds!(
    /// What a directive of a policy says the sources of. Who may frame a
    /// page, `frame-ancestors`, `SecurityHeaders` writes from its own
    /// choice in place of the policy's, where that choice is made.
    CspDirective = "Lunarlight\\Http\\CspDirective", default DefaultSrc, into csp::Directive, [
        /// Each kind of thing loaded that no other directive names.
        DefaultSrc = "DefaultSrc": "default-src",
        /// Scripts, inline ones among them.
        ScriptSrc = "ScriptSrc": "script-src",
        /// Styles, inline ones among them.
        StyleSrc = "StyleSrc": "style-src",
        /// Images.
        ImgSrc = "ImgSrc": "img-src",
        /// Fonts.
        FontSrc = "FontSrc": "font-src",
        /// What a script may send a request or open a connection to.
        ConnectSrc = "ConnectSrc": "connect-src",
        /// Sound and film.
        MediaSrc = "MediaSrc": "media-src",
        /// Plugins.
        ObjectSrc = "ObjectSrc": "object-src",
        /// Pages framed in this one.
        FrameSrc = "FrameSrc": "frame-src",
        /// Workers.
        WorkerSrc = "WorkerSrc": "worker-src",
        /// An application's manifest.
        ManifestSrc = "ManifestSrc": "manifest-src",
        /// What a `<base>` may name.
        BaseUri = "BaseUri": "base-uri",
        /// Where a form may be sent.
        FormAction = "FormAction": "form-action",
        /// The pages that may frame this one.
        FrameAncestors = "FrameAncestors": "frame-ancestors",
    ]
);

/// Where something a directive names may come from. Only the extension
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\CspSource")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct CspSource(Option<csp::Source>);

#[php_impl]
impl CspSource {
    /// The page's own origin.
    pub fn own_origin() -> Self {
        Self(Some(csp::Source::SelfOnly))
    }

    /// Any host, over TLS.
    pub fn https() -> Self {
        Self(Some(csp::Source::Https))
    }

    /// What a `data:` URL holds in itself.
    pub fn data() -> Self {
        Self(Some(csp::Source::Data))
    }

    /// What the page made, by a `blob:` URL.
    pub fn blob() -> Self {
        Self(Some(csp::Source::Blob))
    }

    /// `host`, at `port`, or at its scheme's where that is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `port` is no port.
    pub fn host(host: &HostName, port: Option<i64>) -> Result<Self, PhpException> {
        let host = held(host.0.as_ref())?.clone();
        Ok(Self(Some(match port {
            Some(port) => csp::Source::HostAt(host, number::count(port, "a port")?),
            None => csp::Source::Host(host),
        })))
    }

    /// Every host under `host`, and not `host` itself.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made `host` with no constructor, which it
    /// never does.
    pub fn under(host: &HostName) -> Result<Self, PhpException> {
        let host = held(host.0.as_ref())?.clone();
        Ok(Self(Some(csp::Source::Under(host))))
    }

    /// Whatever carries the answer's nonce, left out of an answer that has
    /// none.
    pub fn nonce() -> Self {
        Self(Some(csp::Source::Nonce))
    }

    /// The inline script or style whose text has the SHA-256 `digest`, as
    /// `hash('sha256', $text, true)` answers it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `digest` is not 32 bytes.
    pub fn sha256(digest: BinarySlice<u8>) -> Result<Self, PhpException> {
        let digest = <[u8; 32]>::try_from(<&[u8]>::from(digest))
            .map_err(|_| failure::value_error("a SHA-256 digest is 32 bytes"))?;
        Ok(Self(Some(csp::Source::Sha256(digest))))
    }

    /// The same, by its SHA-384 `digest`, as `hash('sha384', $text, true)`
    /// answers it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `digest` is not 48 bytes.
    pub fn sha384(digest: BinarySlice<u8>) -> Result<Self, PhpException> {
        let digest = <[u8; 48]>::try_from(<&[u8]>::from(digest))
            .map_err(|_| failure::value_error("a SHA-384 digest is 48 bytes"))?;
        Ok(Self(Some(csp::Source::Sha384(digest))))
    }

    /// The same, by its SHA-512 `digest`, as `hash('sha512', $text, true)`
    /// answers it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `digest` is not 64 bytes.
    pub fn sha512(digest: BinarySlice<u8>) -> Result<Self, PhpException> {
        let digest = <[u8; 64]>::try_from(<&[u8]>::from(digest))
            .map_err(|_| failure::value_error("a SHA-512 digest is 64 bytes"))?;
        Ok(Self(Some(csp::Source::Sha512(digest))))
    }

    /// What a script that was let in loads itself.
    pub fn strict_dynamic() -> Self {
        Self(Some(csp::Source::StrictDynamic))
    }

    /// WebAssembly compiled by a script.
    pub fn wasm_unsafe_eval() -> Self {
        Self(Some(csp::Source::WasmUnsafeEval))
    }

    /// Any inline script or style, whoever put it in the page.
    pub fn unsafe_inline() -> Self {
        Self(Some(csp::Source::UnsafeInline))
    }

    /// A text run as a script.
    pub fn unsafe_eval() -> Self {
        Self(Some(csp::Source::UnsafeEval))
    }
}

/// A nonce, a number used once, which marks the scripts and the styles the
/// writer of a page put in it. An answer that carries one is never kept. A
/// dump shows its redaction. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Nonce")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Nonce(pub(super) Option<csp::Nonce>);

#[php_impl]
impl Nonce {
    /// The nonce of sixteen drawn bytes, such as `random_bytes(16)` draws,
    /// drawn anew for each answer.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is not sixteen bytes.
    #[php(sensitive(bytes))]
    pub fn from_random(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        let drawn = <[u8; 16]>::try_from(<&[u8]>::from(bytes))
            .map_err(|_| failure::value_error("a nonce is made of 16 random bytes"))?;
        Ok(Self(Some(csp::Nonce::of(drawn))))
    }

    /// The nonce as the page writes it, which an attribute holds as it is.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn expose(&self) -> Result<String, PhpException> {
        super::text_from(self.0.as_ref(), csp::Nonce::as_str)
    }

    /// What a dump shows of it: its redaction.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        let nonce = self.0.as_ref().map(|_| lunarlight_secret::REDACTED);
        shown.insert("nonce", nonce)?;
        Ok(shown)
    }
}

/// A Content-Security-Policy: each directive once, with its sources, in
/// the order they were first set. Each change answers a new policy. Only
/// the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Http\\Csp")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Csp(pub(super) Option<csp::Csp>);

#[php_impl]
impl Csp {
    /// A policy with no directive, which holds a page to nothing.
    pub fn none() -> Self {
        Self(Some(csp::Csp::new()))
    }

    /// The policy of a page that loads what is its own: everything from
    /// its own origin, a script and a style inline only with the answer's
    /// nonce, no plugin, no `<base>`, and its forms sent to its own origin.
    pub fn strict() -> Self {
        Self(Some(csp::Csp::strict()))
    }

    /// The same, `directive` letting in `sources`, a list of `CspSource`s,
    /// and nothing else: nothing at all where there are none.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `sources` is no `CspSource`.
    pub fn set(
        &self,
        directive: CspDirective,
        sources: &ZendHashTable,
    ) -> Result<Self, PhpException> {
        let sources = sources
            .values()
            .map(|source| {
                super::held_by(
                    source,
                    "each source is a Lunarlight\\Http\\CspSource",
                    |source: &CspSource| source.0.as_ref(),
                )
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        let policy = held(self.0.as_ref())?.clone();
        Ok(Self(Some(policy.set(directive.read(), sources))))
    }

    /// The same, without `directive`.
    ///
    /// # Errors
    ///
    /// An `Error` where PHP made it with no constructor, which it never
    /// does.
    pub fn without(&self, directive: CspDirective) -> Result<Self, PhpException> {
        let policy = held(self.0.as_ref())?.clone();
        Ok(Self(Some(policy.without(directive.read()))))
    }

    /// The same, a page asking for what it names over plain HTTP over TLS
    /// instead, as `upgrade-insecure-requests` says.
    ///
    /// # Errors
    ///
    /// As `without()`.
    pub fn upgrading_insecure_requests(&self) -> Result<Self, PhpException> {
        let policy = held(self.0.as_ref())?.clone();
        Ok(Self(Some(policy.upgrading_insecure_requests())))
    }

    /// The same, a script handing the DOM no text where it would run as
    /// HTML or as a script but through a Trusted Types policy, as
    /// `require-trusted-types-for 'script'` says.
    ///
    /// # Errors
    ///
    /// As `without()`.
    pub fn requiring_trusted_types(&self) -> Result<Self, PhpException> {
        let policy = held(self.0.as_ref())?.clone();
        Ok(Self(Some(policy.requiring_trusted_types())))
    }

    /// The same, a page making the Trusted Types policies of `names`, a
    /// list of strings, alone, as `trusted-types` says: none at all where
    /// there are none.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a member of `names` is no string, and a
    /// `ValueError` where one is empty or holds a character other than
    /// letters, digits, `-`, `#`, `=`, `_`, `/`, `@`, `.` and `%`.
    pub fn trusted_types(&self, names: &ZendHashTable) -> Result<Self, PhpException> {
        let names = names
            .values()
            .map(|name| {
                let name = name
                    .str()
                    .ok_or_else(|| failure::type_error("each name is a string"))?;
                csp::PolicyName::new(name).map_err(|refused| named(&refused))
            })
            .collect::<Result<Vec<_>, PhpException>>()?;
        let policy = held(self.0.as_ref())?.clone();
        Ok(Self(Some(policy.trusted_types(names))))
    }

    /// The same, a browser reporting what the policy refused to the group
    /// `group`, which `SecurityHeaders::reportingTo()` names the address
    /// of.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `group` is no key of a structured field: a
    /// lower-case letter or `*`, then lower-case letters, digits, `_`,
    /// `-`, `.` and `*`.
    pub fn report_to(&self, group: &str) -> Result<Self, PhpException> {
        let group = csp::ReportGroup::new(group).map_err(|refused| named(&refused))?;
        let policy = held(self.0.as_ref())?.clone();
        Ok(Self(Some(policy.report_to(group))))
    }

    /// The policy as its header's value, with `nonce` where the answer has
    /// one: empty where the policy says nothing.
    ///
    /// # Errors
    ///
    /// As `without()`.
    pub fn write(&self, nonce: Option<&Nonce>) -> Result<String, PhpException> {
        let nonce = nonce.and_then(|nonce| nonce.0.as_ref());
        Ok(held(self.0.as_ref())?.write(nonce))
    }
}

/// The refusal of a name its grammar does not hold, as PHP refuses an
/// argument: a `ValueError` that says what the crate says.
pub(super) fn named(refused: &csp::NameError) -> PhpException {
    failure::value_error(refused.to_string())
}

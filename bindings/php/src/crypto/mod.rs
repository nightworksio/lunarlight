//! `Lunarlight\Crypto\…`: the hashes, the HMACs and the digests of framed
//! parts every language computes alike, and the encodings bytes are
//! written in, over the crate.
//!
//! A hash, an HMAC and a digest have one answer, which every library gives,
//! so the crate computes them itself rather than through a port, and so
//! does the extension: no PHP function is asked. A hash is an enum whose
//! cases answer their digest (`Hash::Sha256->digest()`), each method a
//! handler registered with its cases when PHP starts the extension
//! (`cases`).
//!
//! A key is held as the crate holds it, in a secret that no printer of
//! PHP reaches: a dump shows its redaction, it has no string, it cannot be
//! serialised, and its bytes leave only through a method whose name starts
//! with `expose`, as in every language. Every parameter that takes a key,
//! or bytes that may be one, is a `SensitiveParameter`, which no trace
//! shows.

mod digest;
mod encoding;
mod key;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use digest::{Bucket, Digest, Framing, Hash, Parts};
pub(crate) use encoding::Encoding;
pub(crate) use key::{KeyError, Reason, SharedKey};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Framing>()
        .enumeration::<Reason>()
        .class::<KeyError>()
        .class::<SharedKey>()
        .class::<Digest>()
        .class::<Parts>()
        .class::<Bucket>()
        .class::<Encoding>()
}

/// Registers `Hash`, whose cases answer their length and their digest,
/// when PHP starts the extension.
///
/// # Errors
///
/// Where PHP refuses it, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    digest::startup()
}

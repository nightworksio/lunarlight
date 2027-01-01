//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// Certificate authorities are those that vouch for a certificate. The origin is the file they were read from, and the reason the words of the library that read them, in English.
pub(crate) fn tls_roots<'m>(origin: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("the certificate authorities in {origin} could not be read: {reason}");
    Message::new("native.tls.roots", english)
        .private("origin", origin)
        .private("reason", reason)
}

/// The client's certificate is what a client shows a server to say who it is. The reason is the words of the library that read it, in English.
pub(crate) fn tls_identity(reason: &str) -> Message<'_> {
    let english = format!("the client's certificate could not be read: {reason}");
    Message::new("native.tls.identity", english)
        .private("reason", reason)
}

/// The server's certificate is what a server shows to say who it is. The reason is the words of the library that read it, in English.
pub(crate) fn tls_certificate(reason: &str) -> Message<'_> {
    let english = format!("the server's certificate could not be read: {reason}");
    Message::new("native.tls.certificate", english)
        .private("reason", reason)
}

/// TLS is what encrypts a connection. The reason is the words of the library that sets it up, in English.
pub(crate) fn tls_unmade(reason: &str) -> Message<'_> {
    let english = format!("TLS could not be set up: {reason}");
    Message::new("native.tls.unmade", english)
        .private("reason", reason)
}

/// The names are those of hosts, which a policy may leave unchecked on a host that cannot check them.
#[cfg(feature = "policy")]
pub(crate) const fn build_unchecked() -> Message<'static> {
    Message::plain("native.build.unchecked", "names can be checked here, so a policy may not leave them unchecked")
}

/// A proxy is a server that sends a request on. Internal addresses are those of a private network, which a policy keeps requests out of unless it allows them.
#[cfg(feature = "policy")]
pub(crate) const fn build_proxied() -> Message<'static> {
    Message::plain("native.build.proxied", "a proxy asked for a name looks it up itself, so a policy that names one has to allow internal addresses")
}

/// A proxy is a server that sends a request on. The reason is why it cannot be used, in English.
#[cfg(feature = "policy")]
pub(crate) fn build_proxy(reason: &str) -> Message<'_> {
    let english = format!("the proxy cannot be used: {reason}");
    Message::new("native.build.proxy", english)
        .private("reason", reason)
}

/// The client is what sends requests. The reason is why it could not be set up, in English.
#[cfg(feature = "policy")]
pub(crate) fn build_unmade(reason: &str) -> Message<'_> {
    let english = format!("the client could not be set up: {reason}");
    Message::new("native.build.unmade", english)
        .private("reason", reason)
}

/// It is said where a client that sends requests could not be made.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("native.explained.means", "Nothing can be sent and no connection made until this is put right.")
}

/// The names are those of hosts, which a policy may leave unchecked.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_unchecked_what() -> Sentence<'static> {
    Sentence::plain("native.explained.unchecked.what", "The policy leaves names unchecked, and they can be checked here.")
}

/// Internal addresses are those of a private network, which a policy keeps requests out of unless it allows them.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_unchecked_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.unchecked.todo", "Use the standard policy, or allow internal addresses if this is for your own services.")
}

/// A proxy is a server that sends a request on. Internal addresses are those of a private network.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_proxied_what() -> Sentence<'static> {
    Sentence::plain("native.explained.proxied.what", "The proxy cannot be used while requests are kept out of internal addresses.")
}

/// A proxy is a server that sends a request on. Internal addresses are those of a private network.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_proxied_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.proxied.todo", "Take the proxy out, or allow internal addresses and have the proxy refuse them.")
}

/// A proxy is a server that sends a request on.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_proxy_what() -> Sentence<'static> {
    Sentence::plain("native.explained.proxy.what", "The proxy could not be used.")
}

/// A proxy is a server that sends a request on. In the clear is without encryption.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_proxy_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.proxy.todo", "Check that the proxy's URL is an http or https URL with a host, and give a user and a password to an https one alone, unless the policy sends them in the clear.")
}

/// Certificate authorities are those that vouch for a certificate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_roots_what() -> Sentence<'static> {
    Sentence::plain("native.explained.roots.what", "The certificate authorities could not be read.")
}

/// PEM is a way to write a certificate as text, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_roots_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.roots.todo", "Check that the file holds certificates in PEM.")
}

/// The client's certificate is what a client shows a server to say who it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_identity_what() -> Sentence<'static> {
    Sentence::plain("native.explained.identity.what", "The client's certificate or its key could not be read.")
}

/// The chain is the client's certificate and those that vouch for it. PEM is a way to write one as text, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_identity_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.identity.todo", "Check that the chain holds certificates and the key a private key, each in PEM.")
}

/// The server's certificate is what a server shows to say who it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_what() -> Sentence<'static> {
    Sentence::plain("native.explained.certificate.what", "The server's certificate or its key could not be read.")
}

/// The chain is the server's certificate and those that vouch for it. PEM is a way to write one as text, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_certificate_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.certificate.todo", "Check that the chain holds certificates and the key is the private key of the first, each in PEM.")
}

/// The client is what sends requests.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_unmade_what() -> Sentence<'static> {
    Sentence::plain("native.explained.unmade.what", "The client could not be set up.")
}

/// A policy says where a client may send a request, and through which proxy.
#[cfg(all(feature = "problem", feature = "policy"))]
pub(crate) const fn explained_unmade_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.unmade.todo", "Check the policy's TLS settings and the address of its proxy.")
}

/// TLS is what encrypts a connection.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tls_what() -> Sentence<'static> {
    Sentence::plain("native.explained.tls.what", "TLS could not be set up.")
}

/// TLS is what encrypts a connection. Certificate authorities are those that vouch for a certificate.
#[cfg(feature = "problem")]
pub(crate) const fn explained_tls_todo() -> Sentence<'static> {
    Sentence::plain("native.explained.tls.todo", "Check the certificate authorities and the certificates TLS is given, as the detail says.")
}

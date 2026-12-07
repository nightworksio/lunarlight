//! What an `ActivityPub` id may be, and the origin it is on.
//!
//! An id is the URL a document is fetched from and the one name it is known
//! by, so ids are compared as they are written. Were two spellings of one
//! URL taken, a check that an id is on an origin could pass for one
//! spelling while the fetch reached another. So an id is taken only where
//! it is written exactly as the WHATWG URL parser, which browsers and most
//! servers read URLs with, writes it back: its scheme and host in lower
//! case, no dot segment, no default port, and a host in ASCII. Its host is
//! a name, never an address, and has no empty label, and it carries no
//! user or password, which would be sent to whoever serves the id.

use url::{Host, Url};

/// What an id may be: an HTTPS URL with no port by default, and a plain
/// HTTP one or one with a port where a server under test is reached so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ids {
    http: bool,
    ports: bool,
}

impl Ids {
    /// HTTPS alone, at its own port: what a server on the open network
    /// serves its documents at.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            http: false,
            ports: false,
        }
    }

    /// With plain HTTP taken as well, as a server under test is reached.
    #[must_use]
    pub const fn with_http(self) -> Self {
        Self { http: true, ..self }
    }

    /// With a port named in the id taken as well.
    #[must_use]
    pub const fn with_ports(self) -> Self {
        Self {
            ports: true,
            ..self
        }
    }

    /// Whether plain HTTP is taken.
    #[must_use]
    pub const fn http(self) -> bool {
        self.http
    }

    /// Whether a port named in the id is taken.
    #[must_use]
    pub const fn ports(self) -> bool {
        self.ports
    }

    /// `id` as a URL, where it is an id these rules take.
    pub(crate) fn url(self, id: &str) -> Option<Url> {
        let url = Url::parse(id).ok()?;
        let Some(Host::Domain(host)) = url.host() else {
            return None;
        };
        let scheme = url.scheme() == "https" || (self.http && url.scheme() == "http");
        let sound = scheme
            && url.as_str() == id
            && (self.ports || url.port().is_none())
            && url.username().is_empty()
            && url.password().is_none()
            && host.split('.').all(|label| !label.is_empty());
        sound.then_some(url)
    }

    /// The origin of `id`, its scheme, its host and any port, where `id` is
    /// one these rules take.
    #[must_use]
    pub fn origin(self, id: &str) -> Option<String> {
        let url = self.url(id)?;
        Some(origin_of(&url))
    }

    /// Whether `one` and `other` are both ids these rules take, on one
    /// origin.
    #[must_use]
    pub fn same_origin(self, one: &str, other: &str) -> bool {
        self.origin(one)
            .is_some_and(|origin| Some(origin) == self.origin(other))
    }
}

/// The origin of a URL these rules took.
pub(crate) fn origin_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{}://{host}:{port}", url.scheme()),
        None => format!("{}://{host}", url.scheme()),
    }
}

/// The host and any port of a URL these rules took, as its `Host` header
/// names it.
pub(crate) fn authority_of(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

/// The document `id` is read from: the id without its fragment. A key's id
/// is most often its actor's id and `#main-key`.
#[must_use]
pub fn document_of(id: &str) -> &str {
    id.split_once('#').map_or(id, |(document, _)| document)
}

#[cfg(test)]
mod tests;

//! A page of this machine's own.

use std::fmt;

use lunarlight_url::{Host, Url};

/// The name every loopback address answers to, and every name under it,
/// which a browser resolves to this machine whatever a resolver says
/// (RFC 6761 §6.3).
const LOCALHOST: &str = "localhost";

/// The address of a page this machine serves to itself, and no other: read
/// as a browser reads it, so that what was checked is what is opened.
#[derive(Clone, PartialEq, Eq)]
pub struct Page(Url);

impl Page {
    /// The page at `address`, `http` or `https` at `localhost`, a name under
    /// it, or a loopback address.
    ///
    /// A server that listens on every address of the machine, `0.0.0.0`, is
    /// at none of them by that name: its page is at `127.0.0.1`.
    ///
    /// ```
    /// use lunarlight_open::Page;
    ///
    /// let page = Page::new("http://LOCALHOST:8080/a b")?;
    /// assert_eq!(page.address(), "http://localhost:8080/a%20b");
    /// assert!(Page::new("https://example.com/").is_err());
    /// # Ok::<(), lunarlight_open::PageError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`PageError::Unreadable`] where a browser would read no URL,
    /// [`PageError::Scheme`] where it is neither `http` nor `https`,
    /// [`PageError::Login`] where it carries one, and
    /// [`PageError::Elsewhere`] where it is at another machine.
    pub fn new(address: &str) -> Result<Self, PageError> {
        let url = Url::parse(address).map_err(|_| PageError::Unreadable)?;
        if !["http", "https"].contains(&url.scheme()) {
            return Err(PageError::Scheme);
        }
        if url.userinfo().is_some() {
            return Err(PageError::Login);
        }
        let named = url
            .host_str()
            .and_then(|host| host.strip_suffix(LOCALHOST))
            .is_some_and(|under| under.is_empty() || under.ends_with('.'));
        let four = matches!(url.host(), Some(Host::Ipv4(address)) if address.is_loopback());
        let six = matches!(url.host(), Some(Host::Ipv6(address)) if address.is_loopback());
        if named || four || six {
            Ok(Self(url))
        } else {
            Err(PageError::Elsewhere)
        }
    }

    /// Its whole address, as a browser writes it: what is opened, and what a
    /// person is shown where nothing could open it. It holds no space, no
    /// double quote and no control character, whatever it was read from.
    #[must_use]
    pub fn address(&self) -> &str {
        self.0.expose_href()
    }
}

/// Where it is served, and neither its path nor its query, which may carry a
/// token.
impl fmt::Debug for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Page")
            .field("scheme", &self.0.scheme())
            .field("host", &self.0.host_str())
            .field("port", &self.0.port_or_known_default())
            .finish_non_exhaustive()
    }
}

/// Why an address is no page of this machine's own. It holds nothing of the
/// address, which may carry a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PageError {
    /// It is no URL.
    Unreadable,
    /// It is neither `http` nor `https`: a file, say, or a program's own
    /// scheme, which would start that program.
    Scheme,
    /// It carries a login.
    Login,
    /// It is at another machine.
    Elsewhere,
}

impl PageError {
    /// Its kind, in `snake_case`: `unreadable`, `scheme`, `login` or
    /// `elsewhere`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::Scheme => "scheme",
            Self::Login => "login",
            Self::Elsewhere => "elsewhere",
        }
    }
}

impl fmt::Display for PageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Unreadable => "the page's address is no URL",
            Self::Scheme => "the page's address is neither http nor https",
            Self::Login => "the page's address carries a login",
            Self::Elsewhere => "the page is at another machine than this one",
        })
    }
}

impl std::error::Error for PageError {}

#[cfg(test)]
mod tests;

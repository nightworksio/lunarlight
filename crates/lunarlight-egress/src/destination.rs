//! Where a request's URL leads, read once for everyone.

use lunarlight_http::base::has_login;
use lunarlight_secret::{Secret, SecretText};
use lunarlight_url::{Host, Url};

use crate::origins;
use crate::outward::Inward;

/// Where a request's URL leads.
///
/// It holds the URL with its secrets in it, so it has no `Debug` and leaves
/// this crate only as a `SecretText`.
pub(crate) struct Destination {
    url: Url,
    host: String,
    origin: String,
}

impl Destination {
    /// Where `text` leads.
    ///
    /// Read as a browser reads it, which is also how the clients read it:
    /// with a backslash ending the host, percent-encoding decoded, and a name
    /// in another script turned into the ASCII one a resolver is asked for.
    ///
    /// A name with an empty label, such as `localhost..` or `.api.example`,
    /// names no host: no DNS name has one, and the one dot a name may end in
    /// is its root's. A URL parser lets one through, and `localhost.%2e` and
    /// `localhost。。` are read as `localhost..`, so it is refused here,
    /// before any check reads a name that is written past what it judges.
    pub(crate) fn of(text: &SecretText) -> Result<Self, Inward> {
        let written = text.expose();
        let url = Url::parse(&written).map_err(|_| Inward::Nameless)?;
        let (Some(origin), Some(host)) = (origins::of(&url), url.host_str()) else {
            return Err(Inward::Nameless);
        };
        if let Some(Host::Domain(name)) = url.host()
            && has_empty_label(name)
        {
            return Err(Inward::Nameless);
        }
        // A login any reader of the text finds, the client's among them.
        if has_login(&written) {
            return Err(Inward::Addressed);
        }
        let host = host.to_owned();
        Ok(Self { url, host, origin })
    }

    /// The host, as a resolver is asked for it.
    pub(crate) fn host(&self) -> &str {
        &self.host
    }

    /// `given`, the text this was read from, spelled so that every reader of
    /// a URL finds this host in it.
    ///
    /// The client may read a URL with another parser than this crate's, and
    /// one that disagrees about the host would send a request checked for one
    /// host to another. Where the text already opens with the plain scheme,
    /// host and port there is nothing to disagree about, and it is kept with
    /// its secrets where they were. Any other spelling is replaced by the one
    /// that was read. Where a secret went in that is not known, so if the
    /// text held one, all of it is held as one, bound to the hosts every
    /// bound secret of the text may go to: a secret spelled again is held
    /// to its hosts as it was. It keeps the name of the one bound secret
    /// the text held, so a refusal still says which secret it is; where
    /// the text held several, no one name is the right one.
    pub(crate) fn spelled(&self, given: SecretText) -> SecretText {
        let plain = given
            .expose()
            .split_at_checked(self.origin.len())
            .is_some_and(|(opening, rest)| {
                opening.eq_ignore_ascii_case(&self.origin) && rest.starts_with('/')
            });
        if plain {
            given
        } else if given.holds_secret() {
            let mut bound = given.carried();
            let name = match (bound.next(), bound.next()) {
                (Some(only), None) => only.name().map(str::to_owned),
                _ => None,
            };
            let whole: Secret<String> = Secret::named_if(name.as_deref(), self.url.expose_href());
            SecretText::secret(match given.bound() {
                Some(bound) => whole.bound_to(bound),
                None => whole,
            })
        } else {
            SecretText::plain(self.url.expose_href())
        }
    }

    /// Where `location`, which a service answered with, leads from here.
    pub(crate) fn onward(&self, location: &str) -> Option<Url> {
        self.url.join(location).ok()
    }

    /// The origin, as every origin is written and compared.
    pub(crate) fn origin(&self) -> &str {
        &self.origin
    }

    /// Whether `next` is on this scheme, host and port.
    pub(crate) fn same_origin(&self, next: &Url) -> bool {
        origins::of(next).as_deref() == Some(self.origin())
    }

    /// Whether this is reached over TLS.
    pub(crate) fn secure(&self) -> bool {
        self.url.scheme() == "https"
    }
}

/// Whether `name`, its root's one dot left out, has an empty label.
pub(crate) fn has_empty_label(name: &str) -> bool {
    let name = name.strip_suffix('.').unwrap_or(name);
    name.split('.').any(str::is_empty)
}

#[cfg(test)]
mod tests;

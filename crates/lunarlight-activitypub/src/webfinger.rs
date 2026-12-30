//! `WebFinger` (RFC 7033): an account such as `alice@social.example` asked
//! of its host, and the answer, a JRD, read and written.
//!
//! An account is found on the host its name ends in, and the answer names
//! the actor's id by its `self` link. The answer may come from a host other
//! than the actor's own, as where an account is named by its owner's domain
//! and served by another, so nothing here holds the two to one origin: the
//! actor's document is fetched next, and its id must be the URL it is
//! fetched from.

use lunarlight_encoding::percent;
use lunarlight_http::base::{has_login, host_and_port};
use lunarlight_http::form::{self, Form};
use lunarlight_http::{HostName, MediaReading, Method, Request};
use lunarlight_json::{New, Node, Value};
use lunarlight_secret::SecretText;
use lunarlight_url::{Host, Url};

use crate::error::{Error, Kind};
use crate::media::{ACTIVITY_JSON, JRD_JSON, is_activity_json};
use crate::read::{Limits, member, object, required, text};
use crate::write;

/// Where a host answers `WebFinger`.
pub const WELL_KNOWN: &str = "/.well-known/webfinger";

/// The relation of the link that names an actor's document.
pub const SELF: &str = "self";

/// The most bytes of a resource read: an account or a URL that names an
/// actor is far shorter.
pub const MOST_RESOURCE: usize = 2048;

/// An account: a user at a host, as `acct:` URIs (RFC 7565) write one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    user: String,
    host: String,
}

impl Account {
    /// The account `text` names: `acct:user@host`, `@user@host` as it is
    /// written in a post, or `user@host`. The host is a host name, with any
    /// port, and is read in lower case; the user is kept as it is written.
    ///
    /// # Errors
    ///
    /// [`Kind::BadResource`] where it is none of these.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let bad = || Error::new(Kind::BadResource);
        if text.len() > MOST_RESOURCE {
            return Err(bad());
        }
        let bare = text
            .strip_prefix("acct:")
            .or_else(|| text.strip_prefix('@'))
            .unwrap_or(text);
        let (user, host) = bare.rsplit_once('@').ok_or_else(bad)?;
        let plain = !user.is_empty()
            && user
                .bytes()
                .all(|byte| byte.is_ascii_graphic() && !b"@/?#[]\"<>\\^`{|}".contains(&byte));
        if !plain || !written_host(host) {
            return Err(bad());
        }
        Ok(Self {
            user: user.to_owned(),
            host: host.to_ascii_lowercase(),
        })
    }

    /// The user.
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// The host, in lower case, with any port.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The account as an `acct:` URI.
    #[must_use]
    pub fn uri(&self) -> String {
        format!("acct:{}@{}", self.user, self.host)
    }
}

/// Whether `host` is a host name, with any port.
///
/// The port is read as `http`'s [`host_and_port`] reads every authority, so
/// an account names a host at the port its request is sent to: digits up to
/// 65535, zeros before them among them.
fn written_host(host: &str) -> bool {
    host_and_port(host).is_ok_and(|(name, _)| HostName::new(name).is_ok())
}

/// What `WebFinger` is asked about: an account, or a URL such as an actor's
/// id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resource {
    /// An account.
    Account(Account),
    /// An `https:` or `http:` URL, and its host.
    Url {
        /// The URL, as it is written.
        url: String,
        /// Its host, in lower case, with any port.
        host: String,
    },
}

impl Resource {
    /// The resource `text` names: a URL where it is an `https:` or `http:`
    /// one on a host name with no login, not even an empty one, and an
    /// account otherwise, as [`Account::parse`] reads it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadResource`] where it is neither.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.len() > MOST_RESOURCE {
            return Err(Kind::BadResource.into());
        }
        let lower = text.get(..8).unwrap_or(text).to_ascii_lowercase();
        let scheme = ["https://", "http://"]
            .into_iter()
            .find(|scheme| lower.starts_with(scheme));
        if let Some(rest) = scheme.and_then(|scheme| text.get(scheme.len()..)) {
            // The URL parser reads `https:///x` as `https://x/`, so a host
            // is taken only where it is written where a host goes.
            if rest.starts_with(['/', '\\']) {
                return Err(Kind::BadResource.into());
            }
            let url = Url::parse(text).map_err(|_| Kind::BadResource)?;
            let host = match url.host() {
                Some(Host::Domain(host)) if !has_login(text) => host,
                _ => return Err(Kind::BadResource.into()),
            };
            let host = match url.port() {
                Some(port) => format!("{host}:{port}"),
                None => host.to_owned(),
            };
            return Ok(Self::Url {
                url: text.to_owned(),
                host,
            });
        }
        Account::parse(text).map(Self::Account)
    }

    /// The host it is asked of.
    #[must_use]
    pub fn host(&self) -> &str {
        match self {
            Self::Account(account) => account.host(),
            Self::Url { host, .. } => host,
        }
    }

    /// The URI a JRD names it by.
    #[must_use]
    pub fn uri(&self) -> String {
        match self {
            Self::Account(account) => account.uri(),
            Self::Url { url, .. } => url.clone(),
        }
    }
}

/// The request asking the host of `resource` about it, for the links of
/// `rels` alone where any are named, saying it is sent by `agent`, and
/// reading no more of the answer than `limits` read.
#[must_use]
pub fn request(resource: &Resource, rels: &[&str], agent: &str, limits: Limits) -> Request {
    let mut query = format!("resource={}", percent::form(resource.uri().as_bytes()));
    for rel in rels {
        query.push_str("&rel=");
        query.push_str(&percent::form(rel.as_bytes()));
    }
    let url = format!("https://{}{WELL_KNOWN}?{query}", resource.host());
    Request::new(Method::Get, SecretText::plain(url))
        .accepting(JRD_JSON)
        .identified(agent)
        .at_most(limits.most_bytes())
}

/// What a request to [`WELL_KNOWN`] with the query `query` asks: its
/// resource, and the relations of the links it asks for, none where it
/// asks for every link.
///
/// # Errors
///
/// [`Kind::Missing`] where it names no resource, and
/// [`Kind::BadResource`] where it names one more than once, or one that
/// [`Resource::parse`] refuses.
pub fn asked(query: &str) -> Result<(Resource, Vec<String>), Error> {
    let mut resources = Vec::new();
    let mut rels = Vec::new();
    // Read as a form is, with no bound but that of the request it came in,
    // so it is always read.
    let unbounded = form::Limits::new().bytes(usize::MAX).fields(usize::MAX);
    let fields = Form::read(query.as_bytes(), unbounded).unwrap_or_default();
    for (key, value) in fields.fields() {
        match key {
            "resource" => resources.push(value.expose().clone()),
            "rel" => rels.push(value.expose().clone()),
            _ => {}
        }
    }
    let resource = match resources.as_slice() {
        [] => return Err(Kind::Missing.into()),
        [resource] => Resource::parse(resource)?,
        _ => return Err(Kind::BadResource.into()),
    };
    Ok((resource, rels))
}

/// A link of a JRD.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    rel: String,
    kind: Option<String>,
    href: Option<String>,
    template: Option<String>,
}

impl Link {
    /// A link of relation `rel`, with no type, target or template.
    #[must_use]
    pub fn new(rel: &str) -> Self {
        Self {
            rel: rel.to_owned(),
            kind: None,
            href: None,
            template: None,
        }
    }

    /// The link, its target of media type `kind`.
    #[must_use]
    pub fn typed(self, kind: &str) -> Self {
        Self {
            kind: Some(kind.to_owned()),
            ..self
        }
    }

    /// The link, to `href`.
    #[must_use]
    pub fn to(self, href: &str) -> Self {
        Self {
            href: Some(href.to_owned()),
            ..self
        }
    }

    /// The link, with the URI template `template`, as a subscribe link
    /// writes where to follow from.
    #[must_use]
    pub fn templated(self, template: &str) -> Self {
        Self {
            template: Some(template.to_owned()),
            ..self
        }
    }

    /// Its relation.
    #[must_use]
    pub fn rel(&self) -> &str {
        &self.rel
    }

    /// Its target's media type, where it names one.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// Its target, where it has one.
    #[must_use]
    pub fn href(&self) -> Option<&str> {
        self.href.as_deref()
    }

    /// Its template, where it has one.
    #[must_use]
    pub fn template(&self) -> Option<&str> {
        self.template.as_deref()
    }

    /// The link `node` is.
    fn read(node: Node<'_>) -> Result<Self, Error> {
        if !matches!(node.value(), Value::Object(_)) {
            return Err(Kind::Shape.into());
        }
        let owned = |found: Option<&str>| found.map(str::to_owned);
        Ok(Self {
            rel: required(node, "rel")?.to_owned(),
            kind: owned(text(node, "type")?),
            href: owned(text(node, "href")?),
            template: owned(text(node, "template")?),
        })
    }

    /// The link as a JSON value, its members in the order RFC 7033 lists
    /// them, and its template last.
    fn json(&self) -> New<'_> {
        write::object([
            ("rel", Some(New::String(&self.rel))),
            ("type", self.kind.as_deref().map(New::String)),
            ("href", self.href.as_deref().map(New::String)),
            ("template", self.template.as_deref().map(New::String)),
        ])
    }
}

/// A JSON Resource Descriptor: what `WebFinger` answers of a resource.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Jrd {
    subject: Option<String>,
    aliases: Vec<String>,
    links: Vec<Link>,
}

impl Jrd {
    /// A JRD of `subject`, with no alias and no link.
    #[must_use]
    pub fn new(subject: &str) -> Self {
        Self {
            subject: Some(subject.to_owned()),
            ..Self::default()
        }
    }

    /// What `WebFinger` answers of `account`, whose actor has the id `actor`:
    /// the actor's id as an alias, and as the target of a `self` link of
    /// `ActivityPub` JSON.
    #[must_use]
    pub fn of_actor(account: &Account, actor: &str) -> Self {
        Self::new(&account.uri())
            .alias(actor)
            .link(Link::new(SELF).typed(ACTIVITY_JSON).to(actor))
    }

    /// The JRD, with `alias` among its aliases.
    #[must_use]
    pub fn alias(mut self, alias: &str) -> Self {
        self.aliases.push(alias.to_owned());
        self
    }

    /// The JRD, with `link` among its links.
    #[must_use]
    pub fn link(mut self, link: Link) -> Self {
        self.links.push(link);
        self
    }

    /// The JRD `body` is, read within `limits`. A link that names no
    /// relation is refused, and so is a member read that is not of its
    /// type; members that are not read, such as `properties`, may be
    /// anything.
    ///
    /// # Errors
    ///
    /// The body cannot be read, or a member read is not of its type.
    pub fn read(body: &[u8], limits: Limits) -> Result<Self, Error> {
        let document = object(body, limits)?;
        let root = document.root();
        let strings = |key: &str| -> Result<Vec<String>, Error> {
            match member(root, key).map(|found| found.value()) {
                None => Ok(Vec::new()),
                Some(Value::Array(items)) => items
                    .items()
                    .map(|item| item.as_str().map(str::to_owned).ok_or(Kind::Shape.into()))
                    .collect(),
                Some(_) => Err(Kind::Shape.into()),
            }
        };
        let links = match member(root, "links").map(|found| found.value()) {
            None => Vec::new(),
            Some(Value::Array(links)) => links.items().map(Link::read).collect::<Result<_, _>>()?,
            Some(_) => return Err(Kind::Shape.into()),
        };
        Ok(Self {
            subject: text(root, "subject")?.map(str::to_owned),
            aliases: strings("aliases")?,
            links,
        })
    }

    /// Its subject, where it names one.
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// Its aliases.
    #[must_use]
    pub fn aliases(&self) -> &[String] {
        &self.aliases
    }

    /// Its links.
    #[must_use]
    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// The id of the actor it names: the target of its first `self` link
    /// whose type is `ActivityPub` JSON, as servers write either of its two
    /// media types, each type read as `reading` says.
    ///
    /// # Errors
    ///
    /// [`Kind::NoActor`] where it has no such link.
    pub fn actor(&self, reading: MediaReading) -> Result<&str, Error> {
        self.links
            .iter()
            .filter(|link| link.rel == SELF && is_activity_json(link.kind(), reading))
            .find_map(Link::href)
            .ok_or(Kind::NoActor.into())
    }

    /// Whether it is an answer about `resource`: its subject or one of its
    /// aliases names it. An account is compared without regard to case,
    /// as servers take an account's name in any case; a URL is compared as
    /// it is written.
    #[must_use]
    pub fn names(&self, resource: &Resource) -> bool {
        let uri = resource.uri();
        let account = matches!(resource, Resource::Account(_));
        self.subject
            .iter()
            .chain(&self.aliases)
            .any(|named| named == &uri || (account && named.eq_ignore_ascii_case(&uri)))
    }

    /// The JRD as JSON text, to be served as [`JRD_JSON`]: its subject,
    /// its aliases where it has any, and its links, in the order RFC 7033
    /// lists them, the same bytes in every build.
    #[must_use]
    pub fn to_json(&self) -> String {
        let aliases = (!self.aliases.is_empty()).then(|| New::strings(&self.aliases));
        write::object([
            ("subject", self.subject.as_deref().map(New::String)),
            ("aliases", aliases),
            (
                "links",
                Some(New::Array(self.links.iter().map(Link::json).collect())),
            ),
        ])
        .compact()
    }
}

#[cfg(test)]
mod tests;

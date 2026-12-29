//! `Lunarlight\ActivityPub\WebFinger\…` (RFC 7033): an `Account` or a URL
//! asked about as a `Resource`, what a request `Asked`, and the answer, a
//! `Jrd` of `Link`s, read and written. The answer may come from a host
//! other than the actor's own, so nothing here holds the two to one
//! origin: the actor's document is fetched next, and its id must be the
//! URL it is fetched from.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_activitypub::webfinger;

use super::{ActivityPubError, Limits};
use crate::http::{MediaReading, Request, text_of};
use crate::thrown::never_made;

/// An account: a user at a host, as `acct:` URIs (RFC 7565) write one.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\WebFinger\\Account")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Account(webfinger::Account);

#[php_impl]
impl Account {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The account `text` names: `acct:user@host`, `@user@host` as it is
    /// written in a post, or `user@host`. The host is a host name, with any
    /// port, read in lower case; the user is kept as it is written.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadResource` where it is none of
    /// these.
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        let account = webfinger::Account::parse(text);
        account.map(Self).map_err(ActivityPubError::thrown)
    }

    /// The user.
    #[php(getter)]
    pub fn get_user(&self) -> String {
        self.0.user().to_owned()
    }

    /// The host, in lower case, with any port.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.0.host().to_owned()
    }

    /// The account as an `acct:` URI.
    pub fn uri(&self) -> String {
        self.0.uri()
    }
}

/// What `WebFinger` is asked about: an account, or a URL such as an actor's
/// id.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\WebFinger\\Resource")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Resource(webfinger::Resource);

#[php_impl]
impl Resource {
    /// Where a host answers `WebFinger`.
    const WELL_KNOWN: &str = webfinger::WELL_KNOWN;
    /// The most bytes of a resource read: an account or a URL that names an
    /// actor is far shorter.
    const MOST_BYTES: usize = webfinger::MOST_RESOURCE;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The resource `text` names: a URL where it is an `https:` or `http:`
    /// one on a host name with no login, and an account otherwise, as
    /// `Account::parse()` reads it.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadResource` where it is neither.
    pub fn parse(text: &str) -> Result<Self, PhpException> {
        let resource = webfinger::Resource::parse(text);
        resource.map(Self).map_err(ActivityPubError::thrown)
    }

    /// The resource that is `account`.
    pub fn of_account(account: &Account) -> Self {
        Self(webfinger::Resource::Account(account.0.clone()))
    }

    /// The host it is asked of, in lower case, with any port.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.0.host().to_owned()
    }

    /// The account it is, where it is one.
    #[php(getter)]
    pub fn get_account(&self) -> Option<Account> {
        let webfinger::Resource::Account(account) = &self.0 else {
            return None;
        };
        Some(Account(account.clone()))
    }

    /// The URI a JRD names it by.
    pub fn uri(&self) -> String {
        self.0.uri()
    }

    /// The request asking its host about it, for the links of `rels` alone
    /// where any are named, saying it is sent by `agent`, and reading no
    /// more of the answer than `limits` read, the crate's own where they
    /// are left out. An agent that cannot be written as one header is a
    /// fault the request names, which no client sends.
    ///
    /// # Errors
    ///
    /// A `TypeError` where a relation is not a text of UTF-8.
    pub fn request(
        &self,
        rels: &ZendHashTable,
        agent: &str,
        limits: Option<&Limits>,
    ) -> Result<Request, PhpException> {
        let rels = rels.values().map(text_of).collect::<Result<Vec<_>, _>>()?;
        let rels: Vec<&str> = rels.iter().map(String::as_str).collect();
        let request = webfinger::request(&self.0, &rels, agent, Limits::or_own(limits));
        Ok(Request(Some(request)))
    }
}

/// What a request to `Resource::WELL_KNOWN` asks: its resource, and the
/// relations of the links it asks for, none where it asks for every link.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\WebFinger\\Asked")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Asked {
    resource: webfinger::Resource,
    rels: Vec<String>,
}

#[php_impl]
impl Asked {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// What a request with the query `query` asks.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::Missing` where it names no
    /// resource, and of `Reason::BadResource` where it names one more than
    /// once, or one that `Resource::parse()` refuses.
    pub fn of(query: &str) -> Result<Self, PhpException> {
        let (resource, rels) = webfinger::asked(query).map_err(ActivityPubError::thrown)?;
        Ok(Self { resource, rels })
    }

    /// The resource it asks about.
    #[php(getter)]
    pub fn get_resource(&self) -> Resource {
        Resource(self.resource.clone())
    }

    /// The relations of the links it asks for, none where it asks for every
    /// link.
    #[php(getter)]
    pub fn get_rels(&self) -> Vec<String> {
        self.rels.clone()
    }
}

/// A link of a JRD. Each setting answers a new link.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\WebFinger\\Link")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Link(webfinger::Link);

#[php_impl]
impl Link {
    /// The relation of the link that names an actor's document.
    const SELF_REL: &str = webfinger::SELF;

    /// A link of relation `rel`, with no type, target or template.
    pub fn __construct(rel: &str) -> Self {
        Self(webfinger::Link::new(rel))
    }

    /// The same link, its target of media type `kind`.
    pub fn typed(&self, kind: &str) -> Self {
        Self(self.0.clone().typed(kind))
    }

    /// The same link, to `href`.
    pub fn to(&self, href: &str) -> Self {
        Self(self.0.clone().to(href))
    }

    /// The same link, with the URI template `template`, as a subscribe link
    /// writes where to follow from.
    pub fn templated(&self, template: &str) -> Self {
        Self(self.0.clone().templated(template))
    }

    /// Its relation.
    #[php(getter)]
    pub fn get_rel(&self) -> String {
        self.0.rel().to_owned()
    }

    /// Its target's media type, where it names one.
    #[php(getter)]
    pub fn get_kind(&self) -> Option<String> {
        self.0.kind().map(str::to_owned)
    }

    /// Its target, where it has one.
    #[php(getter)]
    pub fn get_href(&self) -> Option<String> {
        self.0.href().map(str::to_owned)
    }

    /// Its template, where it has one.
    #[php(getter)]
    pub fn get_template(&self) -> Option<String> {
        self.0.template().map(str::to_owned)
    }
}

/// A JSON Resource Descriptor: what `WebFinger` answers of a resource. Each
/// setting answers a new one.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\WebFinger\\Jrd")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Jrd(webfinger::Jrd);

#[php_impl]
impl Jrd {
    /// A JRD of `subject`, with no alias and no link.
    pub fn __construct(subject: &str) -> Self {
        Self(webfinger::Jrd::new(subject))
    }

    /// What `WebFinger` answers of `account`, whose actor has the id `actor`:
    /// the actor's id as an alias, and as the target of a `self` link of
    /// `ActivityPub` JSON.
    pub fn of_actor(account: &Account, actor: &str) -> Self {
        Self(webfinger::Jrd::of_actor(&account.0, actor))
    }

    /// The JRD `body` is, read within `limits`, the crate's own where they
    /// are left out. A link that names no relation is refused; members that
    /// are not read, such as `properties`, may be anything.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the body cannot be read, or a member
    /// read is not of its type.
    pub fn read(body: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Self, PhpException> {
        let read = webfinger::Jrd::read(body.into(), Limits::or_own(limits));
        read.map(Self).map_err(ActivityPubError::thrown)
    }

    /// The same JRD, with `alias` among its aliases.
    pub fn alias(&self, alias: &str) -> Self {
        Self(self.0.clone().alias(alias))
    }

    /// The same JRD, with `link` among its links.
    pub fn link(&self, link: &Link) -> Self {
        Self(self.0.clone().link(link.0.clone()))
    }

    /// Its subject, where it names one.
    #[php(getter)]
    pub fn get_subject(&self) -> Option<String> {
        self.0.subject().map(str::to_owned)
    }

    /// Its aliases.
    #[php(getter)]
    pub fn get_aliases(&self) -> Vec<String> {
        self.0.aliases().to_vec()
    }

    /// Its links.
    #[php(getter)]
    pub fn get_links(&self) -> Vec<Link> {
        self.0.links().iter().cloned().map(Link).collect()
    }

    /// The id of the actor it names: the target of its first `self` link
    /// whose type is `ActivityPub` JSON, each type read as `reading` says.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::NoActor` where it has no such
    /// link.
    #[php(defaults(reading = MediaReading::Strict))]
    pub fn actor(&self, reading: MediaReading) -> Result<String, PhpException> {
        let actor = self
            .0
            .actor(reading.read())
            .map_err(ActivityPubError::thrown)?;
        Ok(actor.to_owned())
    }

    /// Whether it is an answer about `resource`: its subject or one of its
    /// aliases names it, an account in any case and a URL as it is written.
    pub fn names(&self, resource: &Resource) -> bool {
        self.0.names(&resource.0)
    }

    /// The JRD as JSON text, to be served as `Media::JRD_JSON`: its subject,
    /// its aliases where it has any, and its links, in the order RFC 7033
    /// lists them, the same bytes in every language.
    pub fn to_json(&self) -> String {
        self.0.to_json()
    }
}

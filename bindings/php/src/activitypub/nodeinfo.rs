//! `Lunarlight\ActivityPub\NodeInfo\…`: what software a server runs, where
//! a server says its document is, `Located`, the document read and written
//! as a `NodeInfo`, with its `Software` and its `Usage`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::ZendHashTable;
use lunarlight_activitypub::{MOST_COUNT, nodeinfo};
use lunarlight_json::New;

use super::{ActivityPubError, Limits};
use crate::http::{Request, pairs_of, text_of};
use crate::number::{count, whole};
use crate::thrown::never_made;

/// Where a server's `NodeInfo` document is, by its discovery document.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\NodeInfo\\Located")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Located(nodeinfo::Located);

#[php_impl]
impl Located {
    /// Where a server answers with its discovery document.
    const WELL_KNOWN: &str = nodeinfo::WELL_KNOWN;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The versions of the schemas read, newest first.
    pub fn versions() -> Vec<String> {
        nodeinfo::VERSIONS.map(str::to_owned).to_vec()
    }

    /// The request for `host`'s discovery document, saying it is sent by
    /// `agent`, reading no more of the answer than `limits` read, the
    /// crate's own where they are left out.
    pub fn discover(host: &str, agent: &str, limits: Option<&Limits>) -> Request {
        Request(Some(nodeinfo::discover(
            host,
            agent,
            Limits::or_own(limits),
        )))
    }

    /// The discovery document of a server whose `NodeInfo` document, in schema
    /// 2.1, is at `href`, to be served at `Located::WELL_KNOWN`.
    pub fn links(href: &str) -> String {
        nodeinfo::links(href)
    }

    /// Where the newest schema that `body`, a discovery document read
    /// within `limits`, the crate's own where they are left out, lists is.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the body cannot be read, its links are
    /// not of their type, or of `Reason::NoSchema` where it lists no schema
    /// that is read.
    pub fn read(body: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Self, PhpException> {
        let read = nodeinfo::Located::read(body.into(), Limits::or_own(limits));
        read.map(Self).map_err(ActivityPubError::thrown)
    }

    /// The version of its schema.
    #[php(getter)]
    pub fn get_version(&self) -> &'static str {
        self.0.version()
    }

    /// Where it is.
    #[php(getter)]
    pub fn get_href(&self) -> String {
        self.0.href().to_owned()
    }

    /// The request for it, saying it is sent by `agent`, reading no more of
    /// the answer than `limits` read, the crate's own where they are left
    /// out.
    pub fn fetch(&self, agent: &str, limits: Option<&Limits>) -> Request {
        Request(Some(self.0.fetch(agent, Limits::or_own(limits))))
    }
}

/// The software a server runs.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\NodeInfo\\Software")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Software(nodeinfo::Software);

#[php_impl]
impl Software {
    /// The software `name`, in lower case as the schema writes it, such as
    /// `mastodon`, at `version`, its source at `repository` and its home
    /// page at `homepage`, each where the server says.
    pub fn __construct(
        name: String,
        version: Option<String>,
        repository: Option<String>,
        homepage: Option<String>,
    ) -> Self {
        Self(nodeinfo::Software {
            name,
            version,
            repository,
            homepage,
        })
    }

    /// Its name.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name.clone()
    }

    /// Its version, where the server says.
    #[php(getter)]
    pub fn get_version(&self) -> Option<String> {
        self.0.version.clone()
    }

    /// Where its source is, where the server says.
    #[php(getter)]
    pub fn get_repository(&self) -> Option<String> {
        self.0.repository.clone()
    }

    /// Its home page, where the server says.
    #[php(getter)]
    pub fn get_homepage(&self) -> Option<String> {
        self.0.homepage.clone()
    }
}

/// How many use a server, as far as it says.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\NodeInfo\\Usage")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Usage(nodeinfo::Usage);

#[php_impl]
impl Usage {
    /// The greatest count a document states that is read, which every
    /// language reads alike.
    const MOST_COUNT: u64 = MOST_COUNT;

    /// The usage of `users`, of `activeHalfYear` active in the last six
    /// months and `activeMonth` in the last month, and of `localPosts`
    /// made on the server, each where the server says.
    ///
    /// # Errors
    ///
    /// A `ValueError` where a count is below zero.
    pub fn __construct(
        users: Option<i64>,
        activeHalfYear: Option<i64>,
        activeMonth: Option<i64>,
        localPosts: Option<i64>,
    ) -> Result<Self, PhpException> {
        let counted = |given: Option<i64>| given.map(|given| count(given, "a usage")).transpose();
        Ok(Self(nodeinfo::Usage {
            users: counted(users)?,
            active_half_year: counted(activeHalfYear)?,
            active_month: counted(activeMonth)?,
            local_posts: counted(localPosts)?,
        }))
    }

    /// Its users.
    #[php(getter)]
    pub fn get_users(&self) -> Option<i64> {
        self.0.users.map(whole)
    }

    /// Its users active in the last six months.
    #[php(getter)]
    pub fn get_active_half_year(&self) -> Option<i64> {
        self.0.active_half_year.map(whole)
    }

    /// Its users active in the last month.
    #[php(getter)]
    pub fn get_active_month(&self) -> Option<i64> {
        self.0.active_month.map(whole)
    }

    /// The posts made on it.
    #[php(getter)]
    pub fn get_local_posts(&self) -> Option<i64> {
        self.0.local_posts.map(whole)
    }
}

/// What a server's `NodeInfo` document says of it, read from a server's or
/// written for its own.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\NodeInfo\\NodeInfo")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct NodeInfo(nodeinfo::NodeInfo);

#[php_impl]
impl NodeInfo {
    /// The document of schema `version`, of `software`, speaking
    /// `protocols`, saying whether anyone may sign up where it says, how
    /// many use it, none said where it is left out, and its name where it
    /// gives one.
    pub fn __construct(
        version: String,
        software: &Software,
        protocols: Vec<String>,
        openRegistrations: Option<bool>,
        usage: Option<&Usage>,
        nodeName: Option<String>,
    ) -> Self {
        Self(nodeinfo::NodeInfo {
            version,
            software: software.0.clone(),
            protocols,
            open_registrations: openRegistrations,
            usage: usage.map(|usage| usage.0).unwrap_or_default(),
            node_name: nodeName,
        })
    }

    /// The document `body` is, read within `limits`, the crate's own where
    /// they are left out. The protocols are a list from version 2.0 on, and
    /// before that an object of those taken in and those sent out, read as
    /// one list.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the body cannot be read, names no version
    /// or no software's name, or a member read is not of its type.
    pub fn read(body: BinarySlice<u8>, limits: Option<&Limits>) -> Result<Self, PhpException> {
        let read = nodeinfo::NodeInfo::read(body.into(), Limits::or_own(limits));
        read.map(Self).map_err(ActivityPubError::thrown)
    }

    /// The version of the schema it is written in.
    #[php(getter)]
    pub fn get_version(&self) -> String {
        self.0.version.clone()
    }

    /// The software the server runs.
    #[php(getter)]
    pub fn get_software(&self) -> Software {
        Software(self.0.software.clone())
    }

    /// The protocols it speaks, such as `activitypub`.
    #[php(getter)]
    pub fn get_protocols(&self) -> Vec<String> {
        self.0.protocols.clone()
    }

    /// Whether anyone may sign up, where it says.
    #[php(getter)]
    pub fn get_open_registrations(&self) -> Option<bool> {
        self.0.open_registrations
    }

    /// How many use it.
    #[php(getter)]
    pub fn get_usage(&self) -> Usage {
        Usage(self.0.usage)
    }

    /// Its name, as its `metadata.nodeName` gives it, where it does.
    #[php(getter)]
    pub fn get_node_name(&self) -> Option<String> {
        self.0.node_name.clone()
    }

    /// The document, written in schema 2.1, to be served at the `href` of
    /// `Located::links()`: its members in the order the schema lists them,
    /// the same bytes in every language, with the server's own `metadata`
    /// after its `nodeName`, each a pair of a name and its value as JSON
    /// text, in the order given. One named `nodeName`, or as one before it,
    /// is left out, as readers differ on which of a key written twice they
    /// keep.
    ///
    /// # Errors
    ///
    /// A `TypeError` where an entry of the metadata is not a pair of texts.
    pub fn to_json(&self, metadata: Option<&ZendHashTable>) -> Result<String, PhpException> {
        let given = given(metadata)?;
        Ok(self.0.to_json_with(&written(&given)))
    }

    /// The document as `toJson()` writes it, as RFC 8785 writes it: every
    /// object's members, the metadata's included, sorted by key, and
    /// numbers as ECMAScript writes them.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::Repeated` for an object of the
    /// metadata with a key more than once, of `Reason::Shape` for a number
    /// past the largest double or an integer no double holds, and of
    /// `Reason::NotJson` for a value that is not JSON; a `TypeError` as
    /// `toJson()` throws.
    pub fn to_json_sorted(&self, metadata: Option<&ZendHashTable>) -> Result<String, PhpException> {
        let given = given(metadata)?;
        let sorted = self.0.to_json_sorted_with(&written(&given));
        sorted.map_err(ActivityPubError::thrown)
    }
}

/// The metadata PHP handed over, each a name and its value as JSON text,
/// none where it handed none.
///
/// # Errors
///
/// A `TypeError` where an entry is not a pair of texts.
fn given(metadata: Option<&ZendHashTable>) -> Result<Vec<(String, String)>, PhpException> {
    let pairs = metadata.map(pairs_of).transpose()?.unwrap_or_default();
    pairs
        .into_iter()
        .map(|(name, value)| Ok((text_of(name)?, text_of(value)?)))
        .collect()
}

/// `given` as the crate writes metadata: each value as the JSON text it is.
fn written(given: &[(String, String)]) -> Vec<(&str, New<'_>)> {
    given
        .iter()
        .map(|(name, value)| (name.as_str(), New::Raw(value)))
        .collect()
}

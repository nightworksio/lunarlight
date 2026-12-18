//! `NodeInfo`: what software a server runs and how many use it, found
//! through the discovery document at [`WELL_KNOWN`], read and written.
//!
//! Servers write versions 1.0 to 2.2 of the schema, and the newest that a
//! server lists is read. The members every version has alike are read:
//! what a server leaves out is left out, and none is guessed.

use lunarlight_http::media::JSON;
use lunarlight_http::{Method, Request};
use lunarlight_json::{Integers, New, Node, Options, Value, parse_unique};
use lunarlight_secret::SecretText;

use crate::error::{Error, Kind};
use crate::read::{Limits, count, member, object, required, text};
use crate::write;

/// Where a server lists its `NodeInfo` documents.
pub const WELL_KNOWN: &str = "/.well-known/nodeinfo";

/// The schemas read, newest first, by the version each names.
pub const VERSIONS: [&str; 5] = ["2.2", "2.1", "2.0", "1.1", "1.0"];

/// What a schema's relation starts with, before its version.
const SCHEMA: &str = "http://nodeinfo.diaspora.software/ns/schema/";

/// The member of the metadata that names the server.
const NODE_NAME: &str = "nodeName";

/// The version of a schema `rel` names, where it names one that is read.
/// The relation is written over HTTP; some servers write it over HTTPS,
/// which is read as the same.
fn version(rel: &str) -> Option<&'static str> {
    let rest = rel
        .strip_prefix(SCHEMA)
        .or_else(|| rel.strip_prefix(&SCHEMA.replacen("http:", "https:", 1)))?;
    VERSIONS.into_iter().find(|version| *version == rest)
}

/// The request for `host`'s discovery document, saying it is sent by
/// `agent`, reading no more of the answer than `limits` read.
#[must_use]
pub fn discover(host: &str, agent: &str, limits: Limits) -> Request {
    Request::new(
        Method::Get,
        SecretText::plain(format!("https://{host}{WELL_KNOWN}")),
    )
    .accepting(JSON)
    .identified(agent)
    .at_most(limits.most_bytes())
}

/// Where a server's `NodeInfo` document is, by its discovery document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Located {
    version: &'static str,
    href: String,
}

impl Located {
    /// Where the newest schema that `body`, a discovery document read
    /// within `limits`, lists is.
    ///
    /// # Errors
    ///
    /// The body cannot be read, its links are not of their type, or it
    /// lists no schema that is read.
    pub fn read(body: &[u8], limits: Limits) -> Result<Self, Error> {
        let document = object(body, limits)?;
        let links = match member(document.root(), "links").map(|links| links.value()) {
            Some(Value::Array(links)) => links,
            Some(_) => return Err(Kind::Shape.into()),
            None => return Err(Kind::NoSchema.into()),
        };
        let mut found: Vec<Self> = Vec::new();
        for link in links.items() {
            if !matches!(link.value(), Value::Object(_)) {
                return Err(Kind::Shape.into());
            }
            let (Some(version), Some(href)) =
                (text(link, "rel")?.and_then(version), text(link, "href")?)
            else {
                continue;
            };
            found.push(Self {
                version,
                href: href.to_owned(),
            });
        }
        VERSIONS
            .into_iter()
            .find_map(|newest| found.iter().find(|located| located.version == newest))
            .cloned()
            .ok_or(Kind::NoSchema.into())
    }

    /// The version of its schema.
    #[must_use]
    pub const fn version(&self) -> &'static str {
        self.version
    }

    /// Where it is.
    #[must_use]
    pub fn href(&self) -> &str {
        &self.href
    }

    /// The request for it, saying it is sent by `agent`, reading no more of
    /// the answer than `limits` read.
    #[must_use]
    pub fn fetch(&self, agent: &str, limits: Limits) -> Request {
        Request::new(Method::Get, SecretText::plain(self.href.as_str()))
            .accepting(JSON)
            .identified(agent)
            .at_most(limits.most_bytes())
    }
}

/// The software a server runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Software {
    /// Its name, in lower case as the schema writes it, such as
    /// `mastodon`.
    pub name: String,
    /// Its version, where the server says.
    pub version: Option<String>,
    /// Where its source is, where the server says.
    pub repository: Option<String>,
    /// Its home page, where the server says.
    pub homepage: Option<String>,
}

/// How many use a server, as far as it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    /// Its users.
    pub users: Option<u64>,
    /// Its users active in the last six months.
    pub active_half_year: Option<u64>,
    /// Its users active in the last month.
    pub active_month: Option<u64>,
    /// The posts made on it.
    pub local_posts: Option<u64>,
}

/// What a server's `NodeInfo` document says of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NodeInfo {
    /// The version of the schema it is written in.
    pub version: String,
    /// The software the server runs.
    pub software: Software,
    /// The protocols it speaks, such as `activitypub`.
    pub protocols: Vec<String>,
    /// Whether anyone may sign up, where it says.
    pub open_registrations: Option<bool>,
    /// How many use it.
    pub usage: Usage,
    /// Its name, as its `metadata.nodeName` gives it, where it does.
    pub node_name: Option<String>,
}

impl NodeInfo {
    /// The document `body` is, read within `limits`.
    ///
    /// The protocols are a list from version 2.0 on, and before that an
    /// object of the ones it takes in and the ones it sends out, which are
    /// read as one list.
    ///
    /// # Errors
    ///
    /// The body cannot be read, it names no version or no software's name,
    /// or a member read is not of its type.
    pub fn read(body: &[u8], limits: Limits) -> Result<Self, Error> {
        let document = object(body, limits)?;
        let root = document.root();
        let owned = |found: Option<&str>| found.map(str::to_owned);
        let software = member(root, "software").ok_or(Kind::Missing)?;
        let software = Software {
            name: required(software, "name")?.to_owned(),
            version: owned(text(software, "version")?),
            repository: owned(text(software, "repository")?),
            homepage: owned(text(software, "homepage")?),
        };
        let protocols = match member(root, "protocols") {
            None => Vec::new(),
            Some(found) => match found.value() {
                Value::Array(_) => strings(found)?,
                Value::Object(_) => {
                    let mut both = Vec::new();
                    for side in ["inbound", "outbound"] {
                        if let Some(listed) = member(found, side) {
                            both.extend(strings(listed)?);
                        }
                    }
                    both.dedup();
                    both
                }
                _ => return Err(Kind::Shape.into()),
            },
        };
        let open_registrations = match member(root, "openRegistrations").map(|found| found.value())
        {
            None => None,
            Some(Value::Bool(open)) => Some(open),
            Some(_) => return Err(Kind::Shape.into()),
        };
        let usage = match member(root, "usage") {
            None => Usage::default(),
            Some(usage) => {
                let users = member(usage, "users");
                let user = |key: &str| {
                    users
                        .map(|users| count(users, key))
                        .transpose()
                        .map(Option::flatten)
                };
                Usage {
                    users: user("total")?,
                    active_half_year: user("activeHalfyear")?,
                    active_month: user("activeMonth")?,
                    local_posts: count(usage, "localPosts")?,
                }
            }
        };
        // A `metadata` that is no object, as diaspora's `[]`, has no member
        // and so names no server.
        let node_name = match member(root, "metadata") {
            Some(metadata) => owned(text(metadata, NODE_NAME)?),
            None => None,
        };
        Ok(Self {
            version: required(root, "version")?.to_owned(),
            software,
            protocols,
            open_registrations,
            usage,
            node_name,
        })
    }

    /// The document, written in schema 2.1, to be served at the `href` of
    /// [`links`]: its members in the order the schema lists them, the same
    /// bytes in every build.
    #[must_use]
    pub fn to_json(&self) -> String {
        self.to_json_with(&[])
    }

    /// The document as [`to_json`](Self::to_json) writes it, with the
    /// server's own `metadata` after its `nodeName`, each entry a name and
    /// its value, in the order given: where a server says where it lists
    /// what else it serves, for one.
    ///
    /// An entry named `nodeName`, which is [`node_name`](Self::node_name)'s,
    /// or named as an entry before it, is left out: readers differ on which
    /// of a key written twice they keep.
    ///
    /// ```
    /// use lunarlight_activitypub::nodeinfo::{NodeInfo, Software};
    /// use lunarlight_json::New;
    ///
    /// let info = NodeInfo {
    ///     version: "2.1".to_owned(),
    ///     software: Software { name: "relay".to_owned(), ..Software::default() },
    ///     node_name: Some("Relay".to_owned()),
    ///     ..NodeInfo::default()
    /// };
    /// let written = info.to_json_with(&[
    ///     ("feeds", New::strings(&["https://relay.example/feed"])),
    ///     ("nodeName", New::String("Another")),
    /// ]);
    /// assert!(written.ends_with(
    ///     r#""metadata":{"nodeName":"Relay","feeds":["https://relay.example/feed"]}}"#
    /// ));
    /// ```
    #[must_use]
    pub fn to_json_with(&self, metadata: &[(&str, New<'_>)]) -> String {
        let software = &self.software;
        let usage = &self.usage;
        let counts = [
            usage.users,
            usage.active_half_year,
            usage.active_month,
            usage.local_posts,
        ]
        .map(|count| count.map(|count| count.to_string()));
        let [total, half_year, month, posts] = counts
            .each_ref()
            .map(|count| count.as_deref().map(New::Number));
        let empty = || New::Array(Vec::new());
        write::object([
            ("version", Some(New::String("2.1"))),
            (
                "software",
                Some(write::object([
                    ("name", Some(New::String(&software.name))),
                    ("version", software.version.as_deref().map(New::String)),
                    (
                        "repository",
                        software.repository.as_deref().map(New::String),
                    ),
                    ("homepage", software.homepage.as_deref().map(New::String)),
                ])),
            ),
            ("protocols", Some(New::strings(&self.protocols))),
            (
                "services",
                Some(New::Object(vec![
                    ("inbound", empty()),
                    ("outbound", empty()),
                ])),
            ),
            (
                "openRegistrations",
                Some(New::Bool(self.open_registrations.unwrap_or(false))),
            ),
            (
                "usage",
                Some(write::object([
                    (
                        "users",
                        Some(write::object([
                            ("total", total),
                            ("activeHalfyear", half_year),
                            ("activeMonth", month),
                        ])),
                    ),
                    ("localPosts", posts),
                ])),
            ),
            ("metadata", Some(New::Object(self.metadata(metadata)))),
        ])
        .compact()
    }

    /// The document as [`to_json_with`](Self::to_json_with) writes it, with
    /// the members of every object sorted by key, the metadata given and
    /// the objects within it included: for a server whose document is
    /// compared byte for byte with one a writer of sorted maps made.
    ///
    /// It is written as RFC 8785 writes a value, as
    /// [`Document::canonical`](lunarlight_json::Document::canonical) does:
    /// keys in the order of their UTF-16 code units, which is the order of
    /// their bytes but for a key past U+FFFF against one from U+E000 to
    /// U+FFFF, and every number as ECMAScript writes the double it reads
    /// as, so a metadata number given as `1.50` is written `1.5`. A raw
    /// value is read, and its objects sorted too.
    ///
    /// ```
    /// use lunarlight_activitypub::nodeinfo::{NodeInfo, Software};
    /// use lunarlight_json::New;
    ///
    /// let info = NodeInfo {
    ///     version: "2.1".to_owned(),
    ///     software: Software { name: "relay".to_owned(), ..Software::default() },
    ///     node_name: Some("Relay".to_owned()),
    ///     ..NodeInfo::default()
    /// };
    /// let limits = New::Object(vec![("posts", New::Number("5")), ("bytes", New::Number("1.50"))]);
    /// let written = info.to_json_sorted_with(&[("limits", limits)]).unwrap();
    /// assert!(written.starts_with(
    ///     r#"{"metadata":{"limits":{"bytes":1.5,"posts":5},"nodeName":"Relay"},"openRegistrations""#
    /// ));
    /// ```
    ///
    /// # Errors
    ///
    /// A value of the metadata that has no form so written: [`Kind::Repeated`]
    /// for an object in it with a key more than once, which RFC 8785 has
    /// no order for and readers differ on; [`Kind::Shape`] for a number
    /// past the largest double, or an integer that no double holds, as a
    /// count past [`MOST_COUNT`](crate::MOST_COUNT) may be; and
    /// [`Kind::NotJson`] for a raw value or a number that is not JSON.
    pub fn to_json_sorted_with(&self, metadata: &[(&str, New<'_>)]) -> Result<String, Error> {
        let written = self.to_json_with(metadata);
        // The text is this document's own, and is read whole however long
        // and deep its metadata makes it: neither reading nor writing it
        // calls itself for each level, so no depth overflows the stack.
        let options = Options::new().limits(
            lunarlight_json::Limits::default()
                .bytes(usize::MAX)
                .depth(usize::MAX),
        );
        // A key written twice is refused before any number is read, so a
        // document with both faults is refused as repeated in every language.
        parse_unique(&written, &options)
            .and_then(|document| document.canonical(Integers::Exact))
            .map_err(|error| unsorted(error.reason()))
    }

    /// Its `nodeName`, where it has one, and then each of `metadata` whose
    /// name is not one of those before it.
    fn metadata<'v>(&'v self, metadata: &[(&'v str, New<'v>)]) -> Vec<(&'v str, New<'v>)> {
        let mut written: Vec<(&str, New<'_>)> = self
            .node_name
            .as_deref()
            .map(|name| (NODE_NAME, New::String(name)))
            .into_iter()
            .collect();
        for (name, value) in metadata {
            if *name != NODE_NAME && written.iter().all(|(held, _)| held != name) {
                written.push((name, value.clone()));
            }
        }
        written
    }
}

/// Why a document could not be written sorted, by why `lunarlight-json`
/// gave it no canonical form.
fn unsorted(kind: lunarlight_json::Kind) -> Error {
    match kind {
        lunarlight_json::Kind::Repeated => Kind::Repeated,
        lunarlight_json::Kind::Overflow | lunarlight_json::Kind::Inexact => Kind::Shape,
        _ => Kind::NotJson,
    }
    .into()
}

/// The strings `node`, a list, holds.
fn strings(node: Node<'_>) -> Result<Vec<String>, Error> {
    match node.value() {
        Value::Array(items) => items
            .items()
            .map(|item| item.as_str().map(str::to_owned).ok_or(Kind::Shape.into()))
            .collect(),
        _ => Err(Kind::Shape.into()),
    }
}

/// The discovery document of a server whose `NodeInfo` document, in schema
/// 2.1, is at `href`, to be served at [`WELL_KNOWN`].
#[must_use]
pub fn links(href: &str) -> String {
    let rel = format!("{SCHEMA}2.1");
    let link = New::Object(vec![
        ("rel", New::String(&rel)),
        ("href", New::String(href)),
    ]);
    New::Object(vec![("links", New::Array(vec![link]))]).compact()
}

#[cfg(test)]
mod tests;

//! An actor's document, and the key a signature names, read from the
//! document its id names.
//!
//! A signature names its key by an id, and the key is fetched from that
//! id's document. What the document says is believed only of itself: a
//! document is the one it was fetched as only where its `id` is that URL,
//! and a key is an actor's only where that actor's own document lists it.
//! Servers publish a key in one of three ways, and each is read:
//!
//! - in the actor's own document, under `publicKey`, the key's id being
//!   the actor's with a fragment such as `#main-key`;
//! - in a document of the key's own, which names its `owner`; the owner's
//!   document must then list the key before the owner is taken to hold it;
//! - at a URL of the key's own that answers a stub of its actor, whose id
//!   is the actor's and not the key's; that actor's own document must then
//!   list the key, as for a key's own document.
//!
//! A key's owner is on the key's own origin: no document can hand a key to
//! an actor on another server.

use lunarlight_crypto::PublicKey;
use lunarlight_http::Request;
use lunarlight_json::{Node, Value};

use crate::error::{Error, Kind};
use crate::fetch::fetch;
use crate::id::document_of;
use crate::read::{Rules, member, reference, required, streams, text};

/// The types Activity Streams gives an actor.
pub const ACTOR_TYPES: [&str; 5] = ["Application", "Group", "Organization", "Person", "Service"];

/// Whether `node` is an actor, by its `type`.
fn acting(node: Node<'_>) -> bool {
    text(node, "type")
        .ok()
        .flatten()
        .is_some_and(|kind| ACTOR_TYPES.contains(&kind))
}

/// The keys `actor` lists under `publicKey`: one object, or a list of them.
fn listed(actor: Node<'_>) -> Result<Vec<Node<'_>>, Error> {
    match member(actor, "publicKey").map(|keys| (keys, keys.value())) {
        None => Ok(Vec::new()),
        Some((_, Value::Array(keys))) => Ok(keys.items().collect()),
        Some((key, Value::Object(_))) => Ok(vec![key]),
        Some(_) => Err(Kind::Shape.into()),
    }
}

/// The id a listed key has, where it is an object with one.
fn key_id_of(key: Node<'_>) -> Option<&str> {
    match key.value() {
        Value::Object(object) => object.get("id").and_then(|id| id.as_str()),
        _ => None,
    }
}

/// The public key a PEM `PUBLIC KEY` or `RSA PUBLIC KEY` block holds.
fn public(pem: &str) -> Result<PublicKey, Error> {
    PublicKey::from_pem(pem).map_err(|_| Kind::BadKey.into())
}

/// A key an actor lists, as its document writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActorKey {
    id: String,
    owner: Option<String>,
    pem: String,
}

impl ActorKey {
    /// Its id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The owner it names, where it names one.
    #[must_use]
    pub fn owner(&self) -> Option<&str> {
        self.owner.as_deref()
    }

    /// Its PEM, as the document writes it.
    #[must_use]
    pub fn pem(&self) -> &str {
        &self.pem
    }

    /// The public key its PEM holds.
    ///
    /// # Errors
    ///
    /// [`Kind::BadKey`] where the PEM is no public key that is read.
    pub fn public_key(&self) -> Result<PublicKey, Error> {
        public(&self.pem)
    }
}

/// An actor, as its own document describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    id: String,
    kind: String,
    preferred_username: Option<String>,
    name: Option<String>,
    inbox: String,
    shared_inbox: Option<String>,
    outbox: Option<String>,
    followers: Option<String>,
    following: Option<String>,
    keys: Vec<ActorKey>,
}

impl Actor {
    /// The actor whose document `body` is, fetched from `id`, read within
    /// `rules`.
    ///
    /// Its inbox is taken only on the actor's own origin, so no document
    /// can have its reader deliver elsewhere; its shared inbox is taken
    /// where it is on that origin too, from `endpoints.sharedInbox` or, as
    /// some servers write it, from `sharedInbox`. A key it lists without an
    /// id or a PEM is passed over.
    ///
    /// # Errors
    ///
    /// The document cannot be read, is not the one fetched or not an
    /// actor's, names no inbox of its own origin, or a member read is not
    /// of its type.
    pub fn read(body: &[u8], id: &str, rules: &Rules) -> Result<Self, Error> {
        let document = streams(body, rules)?;
        let root = document.root();
        rules.ids.origin(id).ok_or(Kind::BadId)?;
        if text(root, "id")? != Some(id) {
            return Err(Kind::Misnamed.into());
        }
        let kind = required(root, "type")?;
        if !ACTOR_TYPES.contains(&kind) {
            return Err(Kind::NotActor.into());
        }
        let own = |found: Option<&str>| {
            found
                .filter(|inbox| rules.ids.same_origin(inbox, id))
                .map(str::to_owned)
        };
        let inbox = own(text(root, "inbox")?).ok_or(Kind::NoInbox)?;
        let shared = match member(root, "endpoints") {
            Some(endpoints) if matches!(endpoints.value(), Value::Object(_)) => {
                text(endpoints, "sharedInbox")?
            }
            Some(_) => return Err(Kind::Shape.into()),
            None => None,
        };
        let shared = match shared {
            Some(shared) => Some(shared),
            None => text(root, "sharedInbox")?,
        };
        let keys = listed(root)?
            .into_iter()
            .filter_map(|key| {
                Some(ActorKey {
                    id: key_id_of(key)?.to_owned(),
                    owner: key
                        .get("owner".into())
                        .and_then(crate::read::id_of)
                        .map(str::to_owned),
                    pem: key.get("publicKeyPem".into())?.as_str()?.to_owned(),
                })
            })
            .collect();
        let owned = |found: Option<&str>| found.map(str::to_owned);
        Ok(Self {
            id: id.to_owned(),
            kind: kind.to_owned(),
            preferred_username: owned(text(root, "preferredUsername")?),
            name: owned(text(root, "name")?),
            inbox,
            shared_inbox: own(shared),
            outbox: owned(reference(root, "outbox")?),
            followers: owned(reference(root, "followers")?),
            following: owned(reference(root, "following")?),
            keys,
        })
    }

    /// Its id.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Its type: one of [`ACTOR_TYPES`].
    #[must_use]
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// The name it goes by in an account, where it gives one.
    #[must_use]
    pub fn preferred_username(&self) -> Option<&str> {
        self.preferred_username.as_deref()
    }

    /// Its display name, where it gives one.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Its own inbox, which an answer to it alone goes to.
    #[must_use]
    pub fn inbox(&self) -> &str {
        &self.inbox
    }

    /// Its server's shared inbox, where its server has one on its origin.
    #[must_use]
    pub fn shared_inbox(&self) -> Option<&str> {
        self.shared_inbox.as_deref()
    }

    /// Where what is addressed to its followers is delivered to it: its
    /// server's shared inbox, or else its own.
    #[must_use]
    pub fn delivered(&self) -> &str {
        self.shared_inbox.as_deref().unwrap_or(&self.inbox)
    }

    /// Its outbox, where it names one.
    #[must_use]
    pub fn outbox(&self) -> Option<&str> {
        self.outbox.as_deref()
    }

    /// Its followers collection, where it names one.
    #[must_use]
    pub fn followers(&self) -> Option<&str> {
        self.followers.as_deref()
    }

    /// Its following collection, where it names one.
    #[must_use]
    pub fn following(&self) -> Option<&str> {
        self.following.as_deref()
    }

    /// The keys it lists.
    #[must_use]
    pub fn keys(&self) -> &[ActorKey] {
        &self.keys
    }
}

/// A key, and the actor it is known to be held by: by the actor's own
/// document, as [`key`] and [`Claimed::confirm`] read it, or by the word of
/// a caller that [`kept`](Self::kept) it from one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owned {
    key_id: String,
    actor: String,
    key: PublicKey,
    kept: bool,
}

impl Owned {
    /// The key `key_id`, which the caller keeps as `actor`'s from an
    /// earlier delivery, so that a delivery signed with it is checked with
    /// no fetch.
    ///
    /// No document is read here, so the caller vouches for what one said:
    /// that `key_id`, `actor` and `key` are the three of one [`Owned`] that
    /// [`key`] or [`Claimed::confirm`] gave, kept together since where no
    /// stranger writes. A key taken from anywhere else, such as a
    /// [`Claimed`] no owner confirmed or the delivery itself, lets whoever
    /// holds it sign as `actor`.
    ///
    /// What needs no document is held as a confirmation holds it: the key's
    /// id is one `rules` take, and the actor is on its origin. Whether the
    /// actor lists the key still is not known, which
    /// [`is_kept`](Self::is_kept) says: where a delivery does not hold
    /// under a kept key, fetch the key again before the delivery is
    /// refused.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `key_id` is no id `rules` take, and
    /// [`Kind::Misnamed`] where `actor` is none, or is on another origin.
    pub fn kept(key_id: &str, actor: &str, key: PublicKey, rules: &Rules) -> Result<Self, Error> {
        rules.ids.origin(key_id).ok_or(Kind::BadId)?;
        if !rules.ids.same_origin(actor, key_id) {
            return Err(Kind::Misnamed.into());
        }
        Ok(Self {
            key_id: key_id.to_owned(),
            actor: actor.to_owned(),
            key,
            kept: true,
        })
    }

    /// Whether the caller [`kept`](Self::kept) it, where a document read
    /// for this delivery would say that the actor lists it.
    #[must_use]
    pub const fn is_kept(&self) -> bool {
        self.kept
    }

    /// The key's id.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The actor that holds it.
    #[must_use]
    pub fn actor(&self) -> &str {
        &self.actor
    }

    /// The key.
    #[must_use]
    pub const fn key(&self) -> &PublicKey {
        &self.key
    }
}

/// A key whose document names its owner, which the owner's own document
/// must list before the owner is taken to hold it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claimed {
    key_id: String,
    owner: String,
    key: PublicKey,
}

impl Claimed {
    /// The key's id.
    #[must_use]
    pub fn key_id(&self) -> &str {
        &self.key_id
    }

    /// The actor the key's document names as its owner.
    #[must_use]
    pub fn owner(&self) -> &str {
        &self.owner
    }

    /// The request for the owner's document, as [`fetch`] makes it.
    ///
    /// # Errors
    ///
    /// As [`fetch`].
    pub fn fetch(&self, rules: &Rules, agent: &str) -> Result<Request, Error> {
        fetch(&self.owner, rules, agent)
    }

    /// The key, held by its owner, where `body`, the owner's own document,
    /// lists it, with no other owner.
    ///
    /// # Errors
    ///
    /// The document cannot be read, is not the owner's or not an actor's,
    /// or does not list the key as the owner's.
    pub fn confirm(self, body: &[u8], rules: &Rules) -> Result<Owned, Error> {
        let document = streams(body, rules)?;
        let root = document.root();
        if text(root, "id")? != Some(self.owner.as_str()) {
            return Err(Kind::Misnamed.into());
        }
        if !acting(root) {
            return Err(Kind::NotActor.into());
        }
        let lists = listed(root)?.into_iter().any(|key| {
            key_id_of(key) == Some(self.key_id.as_str())
                && key
                    .get("owner".into())
                    .and_then(crate::read::id_of)
                    .is_none_or(|named| named == self.owner)
        });
        if !lists {
            return Err(Kind::Unconfirmed.into());
        }
        Ok(Owned {
            key_id: self.key_id,
            actor: self.owner,
            key: self.key,
            kept: false,
        })
    }
}

/// What the document a key's id names says of the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// The actor's own document lists the key, so the actor holds it.
    Held(Owned),
    /// The key's document names its owner, who must
    /// [confirm](Claimed::confirm) it.
    Claimed(Claimed),
}

/// What `body`, the document `key_id` names, fetched from
/// [`document_of`] it, says of the key, read within `rules`.
///
/// # Errors
///
/// The document cannot be read; `key_id` is no id the rules take; the
/// document is not the one fetched, nor a stub of an actor on the key's
/// origin; it is not an actor's where it lists keys; it lists no such key
/// with a PEM; the PEM holds no key that is read; or it names an owner
/// other than its actor, or one on another origin.
pub fn key(body: &[u8], key_id: &str, rules: &Rules) -> Result<Found, Error> {
    let document = streams(body, rules)?;
    let root = document.root();
    rules.ids.origin(key_id).ok_or(Kind::BadId)?;
    let fetched = document_of(key_id);
    let id = text(root, "id")?.ok_or(Kind::Misnamed)?;
    if member(root, "publicKey").is_none() {
        // The key's own document, naming its owner.
        if id != fetched {
            return Err(Kind::Misnamed.into());
        }
        let owner = reference(root, "owner")?.ok_or(Kind::NoKey)?;
        if !rules.ids.same_origin(owner, key_id) {
            return Err(Kind::Misnamed.into());
        }
        let pem = text(root, "publicKeyPem")?.ok_or(Kind::NoKey)?;
        return Ok(Found::Claimed(Claimed {
            key_id: key_id.to_owned(),
            owner: owner.to_owned(),
            key: public(pem)?,
        }));
    }
    if !acting(root) {
        return Err(Kind::NotActor.into());
    }
    let listed = listed(root)?
        .into_iter()
        .find(|key| key_id_of(*key) == Some(key_id))
        .ok_or(Kind::NoKey)?;
    if listed
        .get("owner".into())
        .and_then(crate::read::id_of)
        .is_some_and(|owner| owner != id)
    {
        return Err(Kind::Misnamed.into());
    }
    let pem = text(listed, "publicKeyPem")?.ok_or(Kind::NoKey)?;
    let key = public(pem)?;
    if id == fetched {
        return Ok(Found::Held(Owned {
            key_id: key_id.to_owned(),
            actor: id.to_owned(),
            key,
            kept: false,
        }));
    }
    // A stub of the actor, served at the key's own URL: the actor it names
    // must list the key in its own document.
    if !rules.ids.same_origin(id, key_id) {
        return Err(Kind::Misnamed.into());
    }
    Ok(Found::Claimed(Claimed {
        key_id: key_id.to_owned(),
        owner: id.to_owned(),
        key,
    }))
}

#[cfg(test)]
mod tests;

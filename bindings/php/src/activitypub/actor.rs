//! `Lunarlight\ActivityPub\Actor`, an actor's document, `ActorKey`, a key it
//! lists, and `Key`, what the document a signature's key id names says of
//! that key: `Owned` by an actor, or `Claimed` by one whose own document
//! must list it.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_activitypub::{ACTOR_TYPES, Found};

use super::{ActivityPubError, Rules};
use crate::crypto::PublicKey;
use crate::http::Request;
use crate::thrown::{made_by_factories, never_made};

/// A key an actor lists, as its document writes it. It is published, so it
/// is shown.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\ActorKey")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct ActorKey(lunarlight_activitypub::ActorKey);

#[php_impl]
impl ActorKey {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Its id.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.id().to_owned()
    }

    /// The owner it names, where it names one.
    #[php(getter)]
    pub fn get_owner(&self) -> Option<String> {
        self.0.owner().map(str::to_owned)
    }

    /// Its PEM, as the document writes it.
    #[php(getter)]
    pub fn get_pem(&self) -> String {
        self.0.pem().to_owned()
    }

    /// The public key its PEM holds.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadKey` where the PEM is no public
    /// key that is read.
    pub fn public_key(&self) -> Result<PublicKey, PhpException> {
        let key = self.0.public_key().map_err(ActivityPubError::thrown)?;
        Ok(PublicKey::of(key))
    }
}

/// An actor, as its own document describes it. Its document is published,
/// so what is read of it is shown.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Actor")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Actor(lunarlight_activitypub::Actor);

#[php_impl]
impl Actor {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The types Activity Streams gives an actor.
    pub fn types() -> Vec<String> {
        ACTOR_TYPES.map(str::to_owned).to_vec()
    }

    /// The actor whose document `body` is, fetched from `id`, read within
    /// `rules`, the crate's own where they are left out. Its inbox is taken
    /// only on the actor's own origin, and its shared inbox where it is on
    /// that origin too; a key it lists without an id or a PEM is passed
    /// over.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the document cannot be read, is not the
    /// one fetched or not an actor's, names no inbox of its own origin, or
    /// a member read is not of its type.
    pub fn read(
        body: BinarySlice<u8>,
        id: &str,
        rules: Option<&Rules>,
    ) -> Result<Self, PhpException> {
        let read = lunarlight_activitypub::Actor::read(body.into(), id, &Rules::or_own(rules));
        read.map(Self).map_err(ActivityPubError::thrown)
    }

    /// Its id.
    #[php(getter)]
    pub fn get_id(&self) -> String {
        self.0.id().to_owned()
    }

    /// Its type, one of `Actor::types()`.
    #[php(getter)]
    pub fn get_kind(&self) -> String {
        self.0.kind().to_owned()
    }

    /// The name it is known by on its server, where it gives one.
    #[php(getter)]
    pub fn get_preferred_username(&self) -> Option<String> {
        self.0.preferred_username().map(str::to_owned)
    }

    /// The name it shows, where it gives one.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.0.name().map(str::to_owned)
    }

    /// Its inbox, on its own origin.
    #[php(getter)]
    pub fn get_inbox(&self) -> String {
        self.0.inbox().to_owned()
    }

    /// The inbox its server shares among its actors, on the actor's origin,
    /// where it names one.
    #[php(getter)]
    pub fn get_shared_inbox(&self) -> Option<String> {
        self.0.shared_inbox().map(str::to_owned)
    }

    /// Its outbox, where it names one.
    #[php(getter)]
    pub fn get_outbox(&self) -> Option<String> {
        self.0.outbox().map(str::to_owned)
    }

    /// The collection of its followers, where it names one.
    #[php(getter)]
    pub fn get_followers(&self) -> Option<String> {
        self.0.followers().map(str::to_owned)
    }

    /// The collection of those it follows, where it names one.
    #[php(getter)]
    pub fn get_following(&self) -> Option<String> {
        self.0.following().map(str::to_owned)
    }

    /// The keys it lists, in the order it lists them.
    #[php(getter)]
    pub fn get_keys(&self) -> Vec<ActorKey> {
        self.0.keys().iter().cloned().map(ActorKey).collect()
    }

    /// Where an activity for it is delivered: its shared inbox where it
    /// names one, and its own inbox otherwise.
    pub fn delivered(&self) -> String {
        self.0.delivered().to_owned()
    }
}

/// A key held by an actor whose document lists it: read from the actor's
/// own document, confirmed by it, or kept by the caller from an earlier
/// delivery. The key is published, so it is shown.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Owned")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Owned(pub(super) lunarlight_activitypub::Owned);

#[php_impl]
impl Owned {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The key `key`, whose id is `key_id`, held by `actor`, as the caller
    /// kept it from an earlier delivery and vouches for it: no document is
    /// read. A delivery that does not hold under it is checked with the key
    /// fetched again before it is refused, as the actor may have changed
    /// its key since.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadId` where the key's id is no id
    /// `rules` take, and of `Reason::Misnamed` where the actor is not on
    /// the key's origin; an `Error` where the key was not made by the
    /// extension, which PHP never makes of a final class of it.
    pub fn kept(
        key_id: &str,
        actor: &str,
        key: &PublicKey,
        rules: Option<&Rules>,
    ) -> Result<Self, PhpException> {
        let rules = Rules::or_own(rules);
        let kept = lunarlight_activitypub::Owned::kept(key_id, actor, key.key()?.clone(), &rules);
        kept.map(Self).map_err(ActivityPubError::thrown)
    }

    /// The key's id.
    #[php(getter)]
    pub fn get_key_id(&self) -> String {
        self.0.key_id().to_owned()
    }

    /// The actor that holds it.
    #[php(getter)]
    pub fn get_actor(&self) -> String {
        self.0.actor().to_owned()
    }

    /// The key.
    #[php(getter)]
    pub fn get_key(&self) -> PublicKey {
        PublicKey::of(self.0.key().clone())
    }

    /// Whether the caller kept it from an earlier delivery, rather than a
    /// document said so now.
    pub fn is_kept(&self) -> bool {
        self.0.is_kept()
    }
}

/// A key whose document names another actor as its owner, whose own
/// document must list it before the key is taken as that actor's.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Claimed")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Claimed(lunarlight_activitypub::Claimed);

#[php_impl]
impl Claimed {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The key's id.
    #[php(getter)]
    pub fn get_key_id(&self) -> String {
        self.0.key_id().to_owned()
    }

    /// The actor it names as its owner.
    #[php(getter)]
    pub fn get_owner(&self) -> String {
        self.0.owner().to_owned()
    }

    /// The request for the owner's document, saying it is sent by `agent`,
    /// as `Document::fetch()` makes it.
    ///
    /// # Errors
    ///
    /// As `Document::fetch()`.
    pub fn fetch(&self, rules: &Rules, agent: &str) -> Result<Request, PhpException> {
        let request = self.0.fetch(&rules.read(), agent);
        request
            .map(|request| Request(Some(request)))
            .map_err(ActivityPubError::thrown)
    }

    /// The key as its owner's, where `body`, the owner's document read
    /// within `rules`, lists it.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the document cannot be read, is not the
    /// owner's or not an actor's, or does not list the key.
    pub fn confirm(
        &self,
        body: BinarySlice<u8>,
        rules: Option<&Rules>,
    ) -> Result<Owned, PhpException> {
        let confirmed = self.0.clone().confirm(body.into(), &Rules::or_own(rules));
        confirmed.map(Owned).map_err(ActivityPubError::thrown)
    }
}

/// What reads the document a signature's key id names. Only its static
/// `read()` is called.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Key")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Key;

#[php_impl]
impl Key {
    /// What `body`, the document `key_id` names, read within `rules`, says
    /// of that key: an `Owned` where the document is the actor's that holds
    /// it, and a `Claimed` where it is the key's own and names its owner,
    /// whose document must list it.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the document cannot be read, the key's id
    /// is no id `rules` take, the document is not the one it names, it
    /// lists no such key, or the key is no public key that is read.
    pub fn read(
        body: BinarySlice<u8>,
        key_id: &str,
        rules: Option<&Rules>,
    ) -> Result<Zval, PhpException> {
        let rules = Rules::or_own(rules);
        let found = lunarlight_activitypub::key(body.into(), key_id, &rules);
        let found = match found.map_err(ActivityPubError::thrown)? {
            Found::Held(owned) => Owned(owned).into_zval(false),
            Found::Claimed(claimed) => Claimed(claimed).into_zval(false),
        };
        found.map_err(PhpException::from)
    }
}

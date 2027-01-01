//! `Lunarlight\ActivityPub\Inbox`, what an inbox checks of a delivery
//! before anything reads its body, `Signed`, a delivery signed as it
//! demands, and `Verified`, one whose signature is its sender's key's.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use jiff::{SignedDuration, Timestamp};
use lunarlight_activitypub::{Delivery, MOST_DIGEST};
use lunarlight_crypto_native::AwsLc;

use super::{Activity, ActivityPubError, Owned, Rules};
use crate::at::At;
use crate::http::{Headers, Request};
use crate::polled::at_once;
use crate::thrown::never_made;
use crate::time::told;

/// An inbox, and what it demands of a delivery: that its signature covers
/// the request's target, its `Host`, its `Date` and a digest where it has a
/// body, and was made within five minutes of now either way, unless it is
/// told otherwise. Each setting answers a new inbox.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Inbox")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Inbox(lunarlight_activitypub::Inbox);

#[php_impl]
impl Inbox {
    /// The most bytes of a `Digest` or a `Content-Digest` header read.
    const MOST_DIGEST: usize = MOST_DIGEST;

    /// The inbox of the server that serves `host`, its name and any port,
    /// as a delivery's `Host` names it.
    pub fn __construct(host: &str) -> Self {
        Self(lunarlight_activitypub::Inbox::new(host))
    }

    /// The same inbox, demanding that a signature covers `covered`, names in
    /// any case, in place of `(request-target)`, `host` and `date`, and a
    /// digest still where a delivery has a body.
    pub fn covering(&self, covered: Vec<String>) -> Self {
        Self(self.0.clone().covering(covered))
    }

    /// The same inbox, taking a delivery signed within `milliseconds` of now
    /// either way.
    pub fn within(&self, milliseconds: i64) -> Self {
        Self(
            self.0
                .clone()
                .within(SignedDuration::from_millis(milliseconds)),
        )
    }

    /// The host it serves.
    #[php(getter)]
    pub fn get_host(&self) -> String {
        self.0.host().to_owned()
    }

    /// The delivery of `method` to `path`, its path and query, with
    /// `headers` and `body` as they were received, signed as the inbox
    /// demands at the time `clock` tells, or PHP's own clock, before any key
    /// is fetched.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` where the signature is missing or cannot be
    /// read, names an algorithm no actor's key is used with, leaves out a
    /// name the inbox demands, was signed outside the window, or covers a
    /// header the delivery lacks; where the `Host` is another host than the
    /// inbox's; or where it carries no digest of its body, or one that
    /// names another body or no algorithm that is checked; a `TypeError`
    /// for a clock of another type.
    #[php(sensitive(path, headers, body))]
    pub fn check(
        &self,
        method: &str,
        path: &str,
        headers: &Headers,
        body: BinarySlice<u8>,
        clock: Option<&Zval>,
    ) -> Result<Signed, PhpException> {
        let signed = Signed {
            inbox: self.0.clone(),
            method: method.to_owned(),
            path: path.to_owned(),
            headers: headers.0.clone(),
            body: <&[u8]>::from(body).to_vec(),
            at: told(clock)?,
            key_id: String::new(),
        };
        let key_id = signed.checked()?.key_id().to_owned();
        Ok(Signed { key_id, ..signed })
    }
}

/// A delivery that is signed as its inbox demands, whose key is still to be
/// fetched and its signature checked. Its headers and its body are not yet
/// anyone's word, so a dump shows the id of the key it names alone.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Signed")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Signed {
    inbox: lunarlight_activitypub::Inbox,
    method: String,
    path: String,
    headers: lunarlight_http::Headers,
    body: Vec<u8>,
    /// The time the inbox's clock told when it was checked, at which it is
    /// checked again as it is verified.
    at: Timestamp,
    key_id: String,
}

#[php_impl]
impl Signed {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The id of the key it is signed with.
    #[php(getter)]
    pub fn get_key_id(&self) -> String {
        self.key_id.clone()
    }

    /// The request for the document of the key it is signed with, saying it
    /// is sent by `agent`, as `Document::fetch()` makes it.
    ///
    /// # Errors
    ///
    /// As `Document::fetch()`.
    pub fn fetch(&self, rules: &Rules, agent: &str) -> Result<Request, PhpException> {
        let request = lunarlight_activitypub::fetch(&self.key_id, &rules.read(), agent);
        request
            .map(|request| Request(Some(request)))
            .map_err(ActivityPubError::thrown)
    }

    /// The delivery's sender, where its signature is `owned`'s key's, as
    /// aws-lc checks it, and its activity, read within `rules`, the crate's
    /// own where they are left out, names that key's owner as its actor,
    /// with its own id, where it has one, on that actor's origin.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::Misnamed` where `owned` is another
    /// key than the one the signature names, of `Reason::Algorithm` where it
    /// is of a kind no delivery is signed with or the signature names
    /// another algorithm than the key is used with, of `Reason::Forged`
    /// where the signature is not the key's, of `Reason::Impersonated`
    /// where the activity names another actor or has its id on another
    /// origin, and the reasons the activity is not read for.
    pub fn verify(&self, owned: &Owned, rules: Option<&Rules>) -> Result<Verified, PhpException> {
        let (signed, rules, verifier) = (self.checked()?, Rules::or_own(rules), AwsLc::verifying());
        // A refusal is `Some`, and a future that waits is `None`.
        let checking = async {
            signed
                .verify(&verifier, &owned.0, &rules)
                .await
                .map_err(Some)
        };
        at_once(checking, None)
            .map(Verified)
            .map_err(|refusal| ActivityPubError::after(refusal, None))
    }
}

impl Signed {
    /// The delivery as its inbox checks it, at the time it was checked:
    /// what held then holds again, as nothing of it has changed.
    fn checked(&self) -> Result<lunarlight_activitypub::Signed<'_>, PhpException> {
        let delivery = Delivery {
            method: &self.method,
            path: &self.path,
            headers: &self.headers,
            body: &self.body,
        };
        let checked = self.inbox.check(delivery, &At(self.at));
        checked.map_err(ActivityPubError::thrown)
    }
}

/// A delivery that passed every check: its sender, its activity, and its
/// name, by which an inbox knows one it has seen.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Verified")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Verified(lunarlight_activitypub::Verified);

#[php_impl]
impl Verified {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The actor that sent it, which holds the key it is signed with.
    #[php(getter)]
    pub fn get_actor(&self) -> String {
        self.0.actor().to_owned()
    }

    /// Its activity.
    #[php(getter)]
    pub fn get_activity(&self) -> Activity {
        Activity(self.0.activity().clone())
    }

    /// The delivery's name in hexadecimal: a digest of what its sender
    /// signed and nothing else, so one delivery has one name however much
    /// of what no signature covers is changed. Keep it for twice the
    /// inbox's window from when the delivery came, and act on a delivery
    /// whose name was not kept yet.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.0.name().hex()
    }
}

//! `Lunarlight\ActivityPub\Outbox`, an activity delivered to an inbox as a
//! signed request, and `Outcome`, what the inbox's answer means, of an
//! `OutcomeKind`.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_activitypub::outbox;
use lunarlight_crypto_native::AwsLc;

use super::{ActivityPubError, Ids};
use crate::at::At;
use crate::crypto::{PrivateKey, drawing_or};
use crate::failure;
use crate::http::{Request, Response, held};
use crate::number::whole;
use crate::polled::at_once;
use crate::thrown::{made_by_factories, never_made};
use crate::time::told;

/// What an inbox's answer to a delivery means, by the name each has in
/// every language.
#[php_enum]
#[php(name = "Lunarlight\\ActivityPub\\OutcomeKind")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeKind {
    /// It took the activity: any success.
    #[php(value = "delivered")]
    Delivered,
    /// The inbox is gone for good, `410`: its follower can be let go.
    #[php(value = "gone")]
    Gone,
    /// It could not take the activity now: a timeout, a rate limit or a
    /// server's fault. Deliver it again later, after the wait it names.
    #[php(value = "later")]
    Later,
    /// It refused the activity, and delivering it again changes nothing.
    #[php(value = "refused")]
    Refused,
}

/// What an inbox's answer to a delivery means, read from its status and its
/// headers.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Outcome")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Outcome {
    kind: OutcomeKind,
    read: outbox::Outcome,
}

#[php_impl]
impl Outcome {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// What it means.
    #[php(getter)]
    pub fn get_kind(&self) -> OutcomeKind {
        self.kind
    }

    /// How long to wait before delivering it again, in milliseconds, where
    /// the inbox is to be tried again later and its `Retry-After` names a
    /// wait.
    #[php(getter)]
    pub fn get_retry_after(&self) -> Option<i64> {
        let outbox::Outcome::Later { retry_after } = self.read else {
            return None;
        };
        retry_after.map(|wait| whole(wait.as_millis()))
    }

    /// The status the inbox answered, where it refused the activity.
    #[php(getter)]
    pub fn get_status(&self) -> Option<i64> {
        let outbox::Outcome::Refused { status } = self.read else {
            return None;
        };
        Some(i64::from(status))
    }
}

/// An activity delivered to an inbox, as a signed request, and the inbox's
/// answer read. Only its static methods are called. The request reaches
/// whatever inbox a follower's document named, so send it through a client
/// that reaches only public addresses, such as `egress`'s.
#[php_class]
#[php(name = "Lunarlight\\ActivityPub\\Outbox")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Outbox;

#[php_impl]
impl Outbox {
    /// The most bytes of an inbox's answer read: only its status and its
    /// headers are used.
    const MOST_ANSWER_BYTES: usize = outbox::MOST_ANSWER_BYTES;

    /// The label a signature of RFC 9421 is written under.
    const LABEL: &str = outbox::LABEL;

    /// The request delivering `activity`, an activity's JSON, to `inbox`,
    /// saying it is sent by `agent`, still to be signed. An agent that
    /// cannot be written as one header is a fault the request names, which
    /// no client sends.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadId` where `inbox` is no id
    /// `ids` take, so that nothing is delivered to an inbox a follower's
    /// document could not have named.
    pub fn delivery(
        inbox: &str,
        activity: BinarySlice<u8>,
        ids: &Ids,
        agent: &str,
    ) -> Result<Request, PhpException> {
        let request = outbox::delivery(inbox, activity.into(), ids.0, agent);
        request
            .map(|request| Request(Some(request)))
            .map_err(ActivityPubError::thrown)
    }

    /// `request` signed by the draft RFC 9421 came of with `key`, whose id
    /// is `keyId`, dated the second `clock` tells, or PHP's own clock: with
    /// its `Date`, with the `Digest` of its body where it has one, and with
    /// its `Signature` over its target, its host, its date, and its digest
    /// and its `Content-Type` where it has a body, the signature held as a
    /// secret. An RSA key names its algorithm `rsa-sha256`, and any other
    /// `hs2019`. It is signed with aws-lc, which draws an ECDSA signature's
    /// nonce from the system's source of random bytes.
    ///
    /// # Errors
    ///
    /// An `ActivityPubError` of `Reason::BadId` where the request's URL
    /// names no host, of `Reason::Algorithm` where the key is of a kind no
    /// delivery is signed with, and of `Reason::Signature` where `keyId`
    /// cannot be written in the header or the key cannot sign; an `Error`
    /// where the request or the key was not made by the extension, which
    /// PHP never makes of a final class of it; a `TypeError` for a clock of
    /// another type.
    #[php(sensitive(key))]
    pub fn sign(
        request: &Request,
        keyId: &str,
        key: &PrivateKey,
        clock: Option<&Zval>,
    ) -> Result<Request, PhpException> {
        made(request, keyId, key, clock, Scheme::Draft)
    }

    /// `request` signed by RFC 9421 with `key`, whose id is `keyId`, made
    /// at the time `clock` tells, or PHP's own clock: with the
    /// `Content-Digest` of its body where it has one, and with its
    /// `Signature-Input` and its `Signature` under `LABEL`, over its method
    /// and its target URI, and its digest and its `Content-Type` where it
    /// has a body, the signature held as a secret. Sign by `sign()` for an
    /// inbox that refuses it. It is signed with aws-lc, as `sign()` is.
    ///
    /// # Errors
    ///
    /// As `sign()`.
    #[php(sensitive(key))]
    pub fn sign_message(
        request: &Request,
        keyId: &str,
        key: &PrivateKey,
        clock: Option<&Zval>,
    ) -> Result<Request, PhpException> {
        made(request, keyId, key, clock, Scheme::Message)
    }

    /// What `response`, an inbox's answer to a delivery, means: a success is
    /// delivered, `410` gone, a timeout, a rate limit or a server's fault
    /// to be tried again, and any other status refused.
    ///
    /// # Errors
    ///
    /// An `Error` where the response was not made by the extension, which PHP
    /// never makes of a final class of it, or the crate answers an outcome PHP
    /// has no case for yet, which no build of the extension's own crate does.
    pub fn outcome(response: &Response) -> Result<Outcome, PhpException> {
        let read = outbox::outcome(held(response.0.as_ref())?);
        let kind = failure::cased(read.name())?;
        Ok(Outcome { kind, read })
    }
}

/// What a request is signed by.
#[derive(Clone, Copy)]
enum Scheme {
    /// The draft RFC 9421 came of.
    Draft,
    /// RFC 9421.
    Message,
}

/// `request` signed by `scheme` with `key`, as `Outbox::sign` and
/// `Outbox::sign_message` say.
///
/// # Errors
///
/// As theirs.
fn made(
    request: &Request,
    key_id: &str,
    key: &PrivateKey,
    clock: Option<&Zval>,
    scheme: Scheme,
) -> Result<Request, PhpException> {
    let (request, key) = (held(request.0.as_ref())?.clone(), key.key()?);
    let clock = At(told(clock)?);
    // aws-lc draws nothing through the source it is handed for any key a
    // delivery is signed with, so it is handed PHP's own.
    let signed = drawing_or(
        None,
        |drawn| {
            let signer = AwsLc::new(drawn);
            // A refusal is `Some`, and a future that waits is `None`.
            let pending = async {
                let made = match scheme {
                    Scheme::Draft => outbox::sign(request, key_id, &signer, key, &clock).await,
                    Scheme::Message => {
                        outbox::sign_message(request, key_id, &signer, key, &clock).await
                    }
                };
                made.map_err(Some)
            };
            at_once(pending, None)
        },
        ActivityPubError::after,
    );
    signed.map(|request| Request(Some(request)))
}

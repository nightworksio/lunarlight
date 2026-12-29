//! `Lunarlight\ActivityPub\…`: the documents a server is found and known
//! by, read within bounds; what an inbox checks of a delivery before
//! anything reads it; and a delivery, a fetch and a discovery as `http`'s
//! requests, over the crate. `WebFinger\…` asks about an account and reads
//! and writes the answer, and `NodeInfo\…` finds, reads and writes what
//! software a server runs.
//!
//! Nothing here sends a request: each is `http`'s, which the caller's own
//! client sends, and an answer is read from `http`'s response. A document
//! is a stranger's word and holds nothing secret, so what is read of it is
//! shown. A delivery's headers may carry a credential and its body is not
//! yet anyone's word, so neither is shown, and every parameter that takes
//! them is a `SensitiveParameter`, as is a private key a request is signed
//! with.
//!
//! A signature is checked and made with aws-lc, which answers at once, at
//! the time the clock the caller hands over tells, or PHP's own.

mod actor;
mod document;
mod error;
mod inbox;
mod nodeinfo;
mod outbox;
mod rules;
mod webfinger;

use ext_php_rs::builders::ModuleBuilder;

use crate::cases;
use crate::identity::Classes;

pub(crate) use actor::{Actor, ActorKey, Claimed, Key, Owned};
pub(crate) use document::{Activity, ActivityObject, Document, Media};
pub(crate) use error::{ActivityPubError, Reason};
pub(crate) use inbox::{Inbox, Signed, Verified};
pub(crate) use nodeinfo::{Located, NodeInfo, Software, Usage};
pub(crate) use outbox::{Outbox, Outcome, OutcomeKind};
pub(crate) use rules::{Context, Ids, Limits, Rules};
pub(crate) use webfinger::{Account, Asked, Jrd, Link, Resource};

/// The classes of the component. `Context` is registered when PHP starts
/// the extension, as `startup` says.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .enumeration::<OutcomeKind>()
        .identity_class::<ActivityPubError>()
        .identity_class::<Ids>()
        .identity_class::<Limits>()
        .identity_class::<Rules>()
        .identity_class::<Media>()
        .identity_class::<Document>()
        .identity_class::<ActorKey>()
        .identity_class::<Actor>()
        .identity_class::<Owned>()
        .identity_class::<Claimed>()
        .identity_class::<Key>()
        .identity_class::<ActivityObject>()
        .identity_class::<Activity>()
        .identity_class::<Inbox>()
        .identity_class::<Signed>()
        .identity_class::<Verified>()
        .identity_class::<Outcome>()
        .identity_class::<Outbox>()
        .identity_class::<Account>()
        .identity_class::<Resource>()
        .identity_class::<Asked>()
        .identity_class::<Link>()
        .identity_class::<Jrd>()
        .identity_class::<Located>()
        .identity_class::<Software>()
        .identity_class::<Usage>()
        .identity_class::<NodeInfo>()
}

/// Registers `Context`, a case of which is the default of a parameter, as
/// `http`'s enums are made.
///
/// # Errors
///
/// Where PHP refuses the enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    cases::plain::<Context>()
}

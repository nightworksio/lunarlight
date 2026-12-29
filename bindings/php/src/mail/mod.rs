//! `Lunarlight\Mail\…`: mail as values, over the crate. A message written
//! as RFC 5322 writes one, with its addresses, encoded words, folding, an
//! HTML alternative, attachments and inline parts; an SMTP dialogue that
//! hands out the bytes to send and reads the bytes received; and, under
//! `Vendors\`, a message handed to a mail provider's HTTP API as `http`'s
//! requests and answers.
//!
//! Nothing here opens a connection: the caller's socket carries a
//! dialogue, and the caller's client sends a provider's request. The
//! driver that carries a dialogue over a connection itself is Rust's
//! alone, as its vectors are.
//!
//! A password and a token are `Secret`s, every line and request that
//! carries one holds it as a secret, and what a message says, an
//! attachment's bytes and a server's words leave through methods alone:
//! no printing of PHP's shows any of them.

mod address;
mod api;
mod attachment;
mod dialogue;
mod error;
mod message;
mod reply;
mod turn;
mod vendor_error;
mod writing;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ClassRef, ZendHashTable};

use crate::failure;
use crate::identity::Classes;
use crate::number::whole;

pub(crate) use address::{Address, Mailbox, MessageId};
pub(crate) use api::{Api, Extras, Sent};
pub(crate) use attachment::Attachment;
pub(crate) use dialogue::{Auth, Dialogue, Mechanism, Next, Opening, Step};
pub(crate) use error::{MailError, Reason, Stage};
pub(crate) use message::{Envelope, Message, Recipients, Written};
pub(crate) use reply::{Replies, Reply};
pub(crate) use turn::{InTurn, Outcome, Waiting};
pub(crate) use vendor_error::{Provider, Reason as VendorReason, VendorError};
pub(crate) use writing::Mail;

/// The classes and enums of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .enumeration::<Stage>()
        .enumeration::<Opening>()
        .enumeration::<Mechanism>()
        .enumeration::<Next>()
        .enumeration::<Provider>()
        .enumeration::<VendorReason>()
        .identity_class::<MailError>()
        .identity_class::<Address>()
        .identity_class::<Mailbox>()
        .identity_class::<MessageId>()
        .identity_class::<Mail>()
        .identity_class::<Recipients>()
        .identity_class::<Envelope>()
        .identity_class::<Attachment>()
        .identity_class::<Message>()
        .identity_class::<Written>()
        .identity_class::<Auth>()
        .identity_class::<Reply>()
        .identity_class::<Replies>()
        .identity_class::<Step>()
        .identity_class::<Dialogue>()
        .identity_class::<VendorError>()
        .identity_class::<Api>()
        .identity_class::<Extras>()
        .identity_class::<Sent>()
        .identity_class::<InTurn>()
        .identity_class::<Waiting>()
        .identity_class::<Outcome>()
}

/// Each of `given`, a list PHP handed over, as the `T` it holds, in order.
///
/// # Errors
///
/// A `TypeError` that says `wanted` where one is no `C`, and what `held`
/// refuses of one.
fn each<C, T>(
    given: &ZendHashTable,
    wanted: &str,
    held: impl Fn(&C) -> Result<T, PhpException>,
) -> Result<Vec<T>, PhpException>
where
    C: ext_php_rs::class::PhpClass,
{
    given
        .values()
        .map(|value| {
            let object = value.extract::<ClassRef<C>>();
            let object = object.ok_or_else(|| failure::type_error(wanted))?;
            held(&object)
        })
        .collect()
}

/// The crate's mailboxes of `given`, a list of `Mailbox`es.
///
/// # Errors
///
/// A `TypeError` where one is no `Mailbox`.
fn mailboxes_of(given: &ZendHashTable) -> Result<Vec<lunarlight_mail::Mailbox>, PhpException> {
    each(given, "a Mailbox was expected", |mailbox: &Mailbox| {
        Ok(mailbox.0.clone())
    })
}

/// The crate's addresses of `given`, a list of `Address`es.
///
/// # Errors
///
/// A `TypeError` where one is no `Address`, and an `Error` where one was
/// not made by the extension.
fn addresses_of(given: &ZendHashTable) -> Result<Vec<lunarlight_mail::Address>, PhpException> {
    each(given, "an Address was expected", |address: &Address| {
        address.held().cloned()
    })
}

/// The crate's message ids of `given`, a list of `MessageId`s.
///
/// # Errors
///
/// A `TypeError` where one is no `MessageId`.
fn ids_of(given: &ZendHashTable) -> Result<Vec<lunarlight_mail::MessageId>, PhpException> {
    each(given, "a MessageId was expected", |id: &MessageId| {
        Ok(id.0.clone())
    })
}

/// How many bytes the message is, or how many recipients it names, of
/// `sizes`, the count and the most a refusal holds where its size is the
/// reason.
fn counted(sizes: Option<(usize, usize)>) -> Option<i64> {
    sizes.map(|(count, _)| whole(count))
}

/// How many bytes or recipients the message may be, of `sizes`, as
/// `counted` reads them.
fn most(sizes: Option<(usize, usize)>) -> Option<i64> {
    sizes.map(|(_, most)| whole(most))
}

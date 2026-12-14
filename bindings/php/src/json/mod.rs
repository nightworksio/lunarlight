//! `Lunarlight\Json\…`: JSON read into a tree that knows the bytes of every
//! value, edited by path with every other byte left as it was, written
//! compactly, laid out or canonically, and JSON-RPC's envelopes written and
//! read, over the crate.
//!
//! The crate's document borrows the text it was read from, which a PHP
//! object cannot hold beside it. So `Document` keeps the text, and a tree
//! of what the crate read of it, each value with its bytes, its key and
//! what it says, which every `Node` PHP holds shares: a node reads nothing
//! again. What the crate plans on a document, an edit, a canonical form, a
//! pointer resolved or an envelope read, it plans on the text read again
//! with the same options, which reads as it did the first time.
//!
//! A text is taken as the bytes PHP holds, and one that is not UTF-8 is
//! refused at its first byte that is no part of a character, as
//! `unexpected`, or as `too_large` where it is past the limits, which the
//! crate refuses before it reads a byte. A document may hold a credential,
//! a token response does, so what a value says is read through a method,
//! never a property, and a refusal says where and why, never what.

mod document;
mod edit;
mod error;
mod options;
mod pointer;
mod rpc;
mod tree;
mod value;

use ext_php_rs::builders::ModuleBuilder;

pub(crate) use document::{Document, Json};
pub(crate) use edit::{Edits, NewValue, Replacement, Session};
pub(crate) use error::{JsonError, PointerError, PointerKind, Reason};
pub(crate) use options::{Integers, Layout, Limits, LineEnd};
pub(crate) use pointer::Pointer;
pub(crate) use rpc::{
    Rpc, RpcAnswer, RpcBatched, RpcCall, RpcFailure, RpcFault, RpcFlaw, RpcInvalid, RpcReply,
    RpcRequest, RpcVersion,
};
pub(crate) use tree::{Key, Node};
pub(crate) use value::{JsonNumber, JsonObject};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Reason>()
        .enumeration::<PointerKind>()
        .enumeration::<LineEnd>()
        .enumeration::<Integers>()
        .enumeration::<RpcVersion>()
        .enumeration::<RpcFlaw>()
        .class::<JsonError>()
        .class::<PointerError>()
        .class::<Limits>()
        .class::<Layout>()
        .class::<Json>()
        .class::<Document>()
        .class::<Node>()
        .class::<Key>()
        .class::<JsonNumber>()
        .class::<JsonObject>()
        .class::<Pointer>()
        .class::<NewValue>()
        .class::<Edits>()
        .class::<Replacement>()
        .class::<Session>()
        .class::<RpcCall>()
        .class::<RpcFailure>()
        .class::<RpcReply>()
        .class::<RpcRequest>()
        .class::<RpcFault>()
        .class::<RpcAnswer>()
        .class::<RpcInvalid>()
        .class::<RpcBatched>()
        .class::<Rpc>()
}

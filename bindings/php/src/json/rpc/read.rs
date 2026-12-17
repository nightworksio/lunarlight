//! `Lunarlight\Json\Rpc` and what it reads: `RpcRequest`, `RpcAnswer` and
//! its `RpcFault`, `RpcInvalid`, and `RpcBatched`, which holds them.

use std::sync::Arc;

use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_json::rpc::{self, Batched};

use super::{HeldId, RpcFlaw, RpcVersion};
use crate::failure;
use crate::json::Document;
use crate::json::tree::{Node, Tree, listed};
use crate::number::whole;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::made_by_factories;

/// A call a server received: its version, its method, whether it is
/// answered with nothing, its parameters and its id. Only `Rpc::requests()`
/// makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcRequest")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct RpcRequest {
    tree: Arc<Tree>,
    version: RpcVersion,
    method: String,
    params: Option<usize>,
    id: Option<HeldId>,
    notification: bool,
}

#[php_impl]
impl RpcRequest {
    /// The version it is written in.
    #[php(getter)]
    pub fn get_version(&self) -> RpcVersion {
        self.version
    }

    /// The method it calls.
    #[php(getter)]
    pub fn get_method(&self) -> String {
        self.method.clone()
    }

    /// Whether it is answered with nothing: it has no id, or, in 1.0, the
    /// id `null`.
    #[php(getter)]
    pub fn get_notification(&self) -> bool {
        self.notification
    }

    /// Its parameters, an array or an object, where it has them.
    pub fn params(&self) -> Option<Node> {
        self.params.map(|at| Node::at(&self.tree, at))
    }

    /// Its id, a string, a `JsonNumber` or `null`, or `null` where it has
    /// none, which `hasId()` tells apart.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the id.
    pub fn id(&self) -> Result<Zval, PhpException> {
        HeldId::php(self.id.as_ref())
    }

    /// Whether it has an id, `null` among them.
    pub fn has_id(&self) -> bool {
        self.id.is_some()
    }
}

/// The error an answer holds: its code and its message where they are
/// what the specification asks, its data where it has some, and the
/// `error` value itself. Only an answer makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcFault")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct RpcFault {
    tree: Arc<Tree>,
    code: Option<i64>,
    message: Option<String>,
    data: Option<usize>,
    node: usize,
}

#[php_impl]
impl RpcFault {
    /// Its code, where it is an integer.
    pub fn code(&self) -> Option<i64> {
        self.code
    }

    /// Its message, where it is a string.
    pub fn message(&self) -> Option<String> {
        self.message.clone()
    }

    /// Its data, where it has some.
    pub fn data(&self) -> Option<Node> {
        self.data.map(|at| Node::at(&self.tree, at))
    }

    /// The `error` value itself.
    pub fn node(&self) -> Node {
        Node::at(&self.tree, self.node)
    }
}

/// What a client was answered: its version, its id, and its result or its
/// fault. Only `Rpc::answers()` makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcAnswer")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone)]
pub struct RpcAnswer {
    tree: Arc<Tree>,
    version: RpcVersion,
    id: Option<HeldId>,
    outcome: Result<usize, RpcFault>,
}

/// An answer of 1.0 to no id with the first value of no text as its
/// result: what an object PHP makes with no constructor holds, which PHP
/// never makes of a final class of an extension.
impl Default for RpcAnswer {
    fn default() -> Self {
        Self {
            tree: Arc::default(),
            version: RpcVersion::default(),
            id: None,
            outcome: Ok(0),
        }
    }
}

#[php_impl]
impl RpcAnswer {
    /// The version it is written in.
    #[php(getter)]
    pub fn get_version(&self) -> RpcVersion {
        self.version
    }

    /// Its id, a string, a `JsonNumber` or `null`, or `null` where it has
    /// none, which `hasId()` tells apart.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the id.
    pub fn id(&self) -> Result<Zval, PhpException> {
        HeldId::php(self.id.as_ref())
    }

    /// Whether it has an id, `null` among them.
    pub fn has_id(&self) -> bool {
        self.id.is_some()
    }

    /// Its result, where it is a success.
    pub fn result(&self) -> Option<Node> {
        self.outcome
            .as_ref()
            .ok()
            .map(|at| Node::at(&self.tree, *at))
    }

    /// Its fault, where it is an error.
    pub fn fault(&self) -> Option<RpcFault> {
        self.outcome.as_ref().err().cloned()
    }
}

/// An envelope that is no JSON-RPC one: what is wrong, where, the version a
/// reply to it is written in, and its id where one was read. Only
/// `Rpc::requests()` and `Rpc::answers()` make one.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcInvalid")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct RpcInvalid {
    reason: RpcFlaw,
    at: usize,
    version: RpcVersion,
    id: Option<HeldId>,
    reply: String,
}

#[php_impl]
impl RpcInvalid {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> RpcFlaw {
        self.reason
    }

    /// The byte of the text the flaw is at: the value that is wrong, the
    /// key written a second time, or the envelope that lacks a member.
    #[php(getter)]
    pub fn get_at(&self) -> i64 {
        whole(self.at)
    }

    /// The version a reply is written in: 1.0 for an object with no
    /// `jsonrpc`, and 2.0 otherwise.
    #[php(getter)]
    pub fn get_version(&self) -> RpcVersion {
        self.version
    }

    /// What is wrong, in `snake_case`, the same in every language.
    pub fn kind(&self) -> &'static str {
        self.reason.name()
    }

    /// Its id, a string, a `JsonNumber` or `null`, or `null` where none was
    /// read, which `hasId()` tells apart.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the id.
    pub fn id(&self) -> Result<Zval, PhpException> {
        HeldId::php(self.id.as_ref())
    }

    /// Whether an id was read, `null` among them.
    pub fn has_id(&self) -> bool {
        self.id.is_some()
    }

    /// The reply a server answers it with, as compact JSON: the error of an
    /// invalid request, to its id, or to `null` where none was read.
    pub fn reply(&self) -> String {
        self.reply.clone()
    }
}

/// An envelope that is no JSON-RPC one turns into the problem its reader
/// sees, under the code the caller gives it, as the crate explains it: its
/// flaw and where it is are all the explanation reads, so the crate's is
/// made again of them.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for RpcInvalid {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        let invalid = rpc::Invalid::new(self.reason.read(), self.at, self.version.read(), None);
        Ok(explained(&invalid, code))
    }
}

/// What a text read for envelopes holds.
#[derive(Clone)]
enum Item {
    Request(RpcRequest),
    Answer(RpcAnswer),
    Invalid(RpcInvalid),
}

/// One envelope, or a batch of them, as they were written: each a request
/// or an answer, or `RpcInvalid`. Only `Rpc` makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\RpcBatched")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct RpcBatched {
    batch: bool,
    items: Vec<Item>,
}

#[php_impl]
impl RpcBatched {
    /// Whether the text is a batch, an array of envelopes, rather than one.
    #[php(getter)]
    pub fn get_is_batch(&self) -> bool {
        self.batch
    }

    /// Each envelope, in the order it is written: one where the text is no
    /// batch.
    ///
    /// # Errors
    ///
    /// None in practice: memory for the list.
    pub fn items(&self) -> Result<Zval, PhpException> {
        let mut items = ZendHashTable::new();
        for item in &self.items {
            let item = match item.clone() {
                Item::Request(request) => request.into_zval(false),
                Item::Answer(answer) => answer.into_zval(false),
                Item::Invalid(invalid) => invalid.into_zval(false),
            };
            items.push(item.map_err(PhpException::from)?)?;
        }
        listed(items)
    }
}

/// What a server received and what a client was answered, read from a
/// document, and replies put in one batch. Its methods are static, and
/// nothing makes one.
#[php_class]
#[php(name = "Lunarlight\\Json\\Rpc")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Rpc;

#[php_impl]
impl Rpc {
    /// The requests `document` holds: one envelope or a batch of them. An
    /// envelope with a key twice is invalid, and a member the
    /// specification does not name is passed over.
    ///
    /// # Errors
    ///
    /// None in practice: an `Error` where the text is not read again.
    pub fn requests(document: &Document) -> Result<RpcBatched, PhpException> {
        let tree = document.tree();
        let read = tree.read()?;
        batched(rpc::requests(&read), |request| {
            let params = request
                .params()
                .map(|node| place(tree, &node))
                .transpose()?;
            Ok(Item::Request(RpcRequest {
                tree: Arc::clone(tree),
                version: RpcVersion::of(request.version()),
                method: request.method().to_owned(),
                params,
                id: request.id().map(HeldId::of),
                notification: request.is_notification(),
            }))
        })
    }

    /// The answers `document` holds: one envelope or a batch of them, as
    /// `requests()` reads them.
    ///
    /// # Errors
    ///
    /// None in practice: an `Error` where the text is not read again.
    pub fn answers(document: &Document) -> Result<RpcBatched, PhpException> {
        let tree = document.tree();
        let read = tree.read()?;
        batched(rpc::answers(&read), |answer| {
            let outcome = match answer.outcome() {
                Ok(result) => Ok(place(tree, &result)?),
                Err(fault) => Err(RpcFault {
                    tree: Arc::clone(tree),
                    code: fault.code(),
                    message: fault.message().map(str::to_owned),
                    data: fault.data().map(|node| place(tree, &node)).transpose()?,
                    node: place(tree, &fault.node())?,
                }),
            };
            Ok(Item::Answer(RpcAnswer {
                tree: Arc::clone(tree),
                version: RpcVersion::of(answer.version()),
                id: answer.id().map(HeldId::of),
                outcome,
            }))
        })
    }

    /// The calls or replies `written`, each compact JSON, as one batch, or
    /// `null` for none: a batch is never empty.
    pub fn batch(written: Vec<String>) -> Option<String> {
        rpc::batch(written)
    }
}

/// What the crate read, each envelope as `item` makes it or as invalid.
///
/// # Errors
///
/// An `Error` for a flaw PHP has no case for, which no build of the
/// extension's own crate reads, and what `item` throws.
fn batched<'d, T>(
    read: Batched<Result<T, rpc::Invalid<'d>>>,
    item: impl Fn(&T) -> Result<Item, PhpException>,
) -> Result<RpcBatched, PhpException> {
    let one = |read: &Result<T, rpc::Invalid<'d>>| match read {
        Ok(read) => item(read),
        Err(invalid) => {
            // Made before it is known to be needed, as a closure for it
            // would be code no envelope runs.
            let unknown =
                failure::failed("the crate read a flaw PHP has no case for", invalid.kind());
            Ok(Item::Invalid(RpcInvalid {
                reason: RpcFlaw::of(invalid.reason()).ok_or(unknown)?,
                at: invalid.at(),
                version: RpcVersion::of(invalid.version()),
                id: invalid.id().map(HeldId::of),
                reply: invalid.reply().compact(),
            }))
        }
    };
    Ok(match read {
        Batched::One(read) => RpcBatched {
            batch: false,
            items: vec![one(&read)?],
        },
        Batched::Batch(read) => RpcBatched {
            batch: true,
            items: read.iter().map(one).collect::<Result<_, PhpException>>()?,
        },
    })
}

/// The place in `tree` of `node`, a value of the text read again.
///
/// # Errors
///
/// An `Error` where it is not there, which the text read again never
/// lacks: it is made before it is known to be needed, as a closure for it
/// would be code no value runs.
fn place(tree: &Tree, node: &lunarlight_json::Node<'_>) -> Result<usize, PhpException> {
    let missing = failure::failed("a value of a text read again", "it is not there");
    tree.place_of(node).ok_or(missing)
}

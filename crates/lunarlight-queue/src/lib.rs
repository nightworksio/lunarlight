//! Layer 3, edges: a queue's name, the type of its messages and a handler,
//! each message that fails tried again by `backoff`'s and `pace`'s rules,
//! and set aside after its last try, with the reason it was.
//!
//! Work that need not be done while a request waits is sent to a queue, and
//! done by a consumer later: a webhook answered at once and acted on after,
//! a mail sent, a page fetched again.
//!
//! Each host has its own queue, or none, and each tells a message, a try
//! and a failure its own way. An application names none of that.
//!
//! It sends a message of its own type, and its handler is handed the
//! message back, with its id and the number of its try, and answers whether
//! the work was done, may pass if tried again, or never will.
//!
//! What is here:
//!
//! - [`QueueName`] and [`MessageId`], each held to what every host takes:
//!   a name of lower-case letters, digits and hyphens, and an id of
//!   printable ASCII, the one an application gives or one drawn at random.
//! - [`Message`], a type of the application's that a queue carries,
//!   written and read back as JSON through `lunarlight-json`, and
//!   [`Unfit`], why a value read is no such message.
//! - [`Envelope`], what a queue's messages say of themselves as events of
//!   CloudEvents 1.0: their source and their type, which the application
//!   names, and [`EventError`], why one was refused.
//! - [`Queue`], a queue of one type of message, its envelope and the
//!   [`Tries`] it is held to, and [`Sender`], the port a host sends with, with
//!   [`DynSender`] and the [`Outgoing`] it is handed; [`SenderError`] is why
//!   a sending failed.
//! - [`Handler`], what does the work of a message, which any async
//!   closure over a [`Received`] message is, and [`Handling`], the work
//!   it is doing; [`WorkError`], `pace`'s, why it did not;
//!   and [`Consumer`], a queue and its handler, which takes a host's
//!   [`Delivery`] and answers a [`Verdict`]: done, tried again after a
//!   wait, or set aside, with an [`Aside`] that says why.
//! - [`Queues`], each consumer of an application by its queue's name, for
//!   a host that is handed a delivery and the name of its queue.
//! - [`Once`], which keeps a mark in a store's `Kv` for each message that
//!   was done, so that a host that may deliver one twice has it done once;
//!   [`Forgotten`] is how many old marks one [`Once::forget`] let go of, and
//!   whether days of them are left, as it walks [`MOST_DAYS`] at most.
//! - [`SqlQueue`], a queue kept in a table of a store's `Sql` database, for
//!   a host with a database and no queue of its own: a native process and
//!   Spin. Each message is claimed for a while, so that two consumers
//!   never take one message, and is taken up again once that while is
//!   over. The messages set aside stay in the table, with their reasons,
//!   until they are taken up again or let go of.
//! - [`Backlog`], what such a queue does whichever store it is in, which a
//!   host polls and [`SqlQueue`] is; [`KvQueue`], one in a key-value store,
//!   for a host with no database; and [`MemoryQueue`], one in the process's
//!   memory, whose messages are lost as it stops. [`Claims`] is how each
//!   claims its messages unless it is told otherwise.
//! - [`Outbox`], messages kept in a table of the database with the data
//!   they belong to, and sent from there to a host's own queue.
//! - [`Letters`], the messages a backlog and an outbox keep set aside, each
//!   a [`Shelf`], for an operator's tools to read, send again and let go of.
//! - [`Receivers`], each receiver of one event with a queue of its own, and
//!   the [`Topic`] the event is sent through to all of them.
//!
//! ```
//! use lunarlight_json::{New, Node, Step};
//! use lunarlight_queue::{
//!     Consumer, Envelope, WorkError, Message, MessageId, Queue, QueueName, Queues, Received, Unfit,
//!     Verdict,
//! };
//! use lunarlight_rand::Undrawn;
//! use lunarlight_testkit::answered;
//!
//! /// A page to fetch again.
//! struct Refetch {
//!     url: String,
//! }
//!
//! impl Message for Refetch {
//!     fn json<R>(&self, write: impl FnOnce(&New<'_>) -> R) -> R {
//!         write(&New::Object(vec![("url", New::String(&self.url))]))
//!     }
//!
//!     fn read(node: Node<'_>) -> Result<Self, Unfit> {
//!         let url = node.get(Step::Key("url")).and_then(|url| url.as_str());
//!         let url = url.ok_or_else(|| Unfit::new("it has no url"))?;
//!         Ok(Self { url: url.to_owned() })
//!     }
//! }
//!
//! let refetch = Envelope::new("https://notes.example/pages", "example.notes.page.refetch")?;
//! let pages = Queue::new(QueueName::new("pages")?, refetch);
//! let fetch = |received: Received<Refetch>| async move {
//!     match received.into_message().url.as_str() {
//!         "" => Err(WorkError::never("it names no page")),
//!         _ => Ok(()),
//!     }
//! };
//! let queues = Queues::new().with(Consumer::new(pages.clone(), fetch, Undrawn))?;
//!
//! // What a host's queue carries, and what the host does as it hands it over.
//! let page = Refetch { url: "/notes".to_owned() };
//! let body = pages.outgoing(MessageId::new("p-1")?, &page)?.envelope();
//! assert_eq!(
//!     body,
//!     concat!(
//!         r#"{"specversion":"1.0","id":"p-1","source":"https://notes.example/pages","#,
//!         r#""type":"example.notes.page.refetch","data":{"url":"/notes"}}"#,
//!     )
//! );
//! let opened = queues.open(pages.name(), &body, 1)?;
//! let delivery = opened.map_err(|aside| aside.to_string())?;
//! assert_eq!(answered(queues.deliver(pages.name(), delivery))?, Ok(Verdict::Done));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # An event another system reads
//!
//! A message is sent as an event of CloudEvents 1.0, in its JSON format,
//! on every host and in the table: its id, the source and the type its
//! [`Envelope`] names, and the message as its data. So a consumer in any
//! language reads a queue, and another system may write to one.
//!
//! A consumer takes the type its queue sends and those
//! [`Envelope::also`] names. An event of any other type is tried again, and
//! set aside after its last try as [`AsideKind::Unknown`]; what is no event,
//! or holds no such message, is set aside at once as
//! [`AsideKind::Unreadable`]. [`Received::event`] is the event, with
//! every attribute its sender gave it.
//!
//! While an application is rolled out, a consumer of the version before may be
//! handed what the new one sends. So a message that changes in a way it cannot
//! read is sent under a type of its own, once every consumer takes both: until
//! then an older one leaves it, for its tries, to a later one.
//!
//! CloudEvents holds an id to one source, so an event of another source is
//! known by a digest of its source and its id: a system that counts from 1
//! never has its event taken for a message of the application's.
//!
//! [`Outgoing::traced`] has a message carry the W3C Trace Context of the
//! span it is sent from, and [`Received::trace`] answers it, the parent of
//! the span its work is done in.
//!
//! The event costs 59 bytes beside its id, its source and its type, 72 more
//! with a trace, and up to 528 with a `tracestate`. It counts to what a
//! host's queue holds: Workers Queues carry 128 kB in one message, SQS a
//! mebibyte. A larger thing is kept in a store and named by its message.
//!
//! # A try, a failure and the last try
//!
//! A message is delivered at least once: a host whose consumer stopped
//! half way delivers it again, and so does a host that cannot tell a
//! message was done. Its tries are counted from 1, the first included, as
//! `lunarlight-pace` counts a request's attempts, and the queue's
//! [`Tries`] says how many it has in all.
//!
//! A failure that may pass is tried again after `lunarlight-backoff`'s
//! doubling wait, spread at random between half of it and all of it, so
//! that the messages that failed together, because the service they call
//! went down, do not all come back together.
//!
//! A failure that names its wait, as a service's `Retry-After` does, is
//! tried again after that wait, unmoved; one that names a wait longer than
//! the queue waits is set aside, as is one that will never pass, which
//! trying again would only repeat.
//!
//! A handler whose work is a request decides between them as
//! `lunarlight-pace` decides whether a request is sent again, through
//! [`WorkError::answered`].
//!
//! A message is set aside after its last try, whatever that try came to,
//! even where it stopped without an answer: work that stops every
//! consumer that takes it does not stop them all for ever. One that
//! cannot be read as its queue's message is set aside at once, as no try
//! would read it otherwise. A message set aside keeps its reason, and is
//! taken up again by hand.
//!
//! # A message sent with its data
//!
//! An application that saves an order and then sends a message about it may
//! stop in between. Where the queue is a table of the same database,
//! [`SqlQueue::statement`] sends the message in the transaction that saves
//! the order.
//!
//! Where it is the host's own, [`Outbox::statement`] writes the
//! message to a table there, and [`Outbox::run`], which a job of the
//! application calls, sends it on: once at least, in order about each
//! thing, whichever of any number of relays takes it.
//!
//! # One event and several receivers
//!
//! An event that several parts of an application act on goes to each in a
//! queue of its own, all of them listed in one place, as [`Receivers`]. Each
//! is tried again and set aside alone, and one that fails holds up no other.
//! A receiver added later is sent the events from then on.
//!
//! # Hosts
//!
//! A host gives the queue it has: Workers Queues on Cloudflare Workers, SQS
//! on AWS Lambda, and a table in the SQL store natively and on Spin.
//!
//! Where it has none, the program keeps its own, a [`Backlog`]: [`SqlQueue`]
//! in a table, [`KvQueue`] in a key-value store, for a host with no database,
//! and [`MemoryQueue`] in the process's memory, for a program with neither,
//! which loses what it holds as it stops. All of them keep the same promises
//! but that one, and [`KeptQueueError`] refuses a store that cannot say that one
//! consumer at a time is handed a message.
//!
//! Nor does [`KvQueue::new`] take a store whose reads may be old, as a message
//! that is done could be done again.
//!
//! [`KvQueue`] begins each key with its queue's name, so a store that makes a
//! key's first part its partition, as `DynamoDB`'s does, keeps each queue in a
//! partition of its own. [`KvQueue::names`] reads the name of every queue it was
//! sent to from a small index under `lunarlight-queue`, for what reaches them
//! all.
//!
//! [`KvQueue`] keeps a message and what is told of it in one value of the store.
//! It refuses a message that leaves less than 512 bytes of the store's largest
//! value, and cuts the reason one is set aside for to what is left.
//!
//! One whose try the store refuses to count, as one sent before with less
//! room, holds up no other: it is set aside with its body, as
//! [`AsideKind::Lapsed`], and taken up again or let go of by hand.
//!
//! A store that names no largest value, as Spin's and Fastly's, refuses in its
//! host's words: a message is refused as it is sent, and a reason is left out
//! where the host refuses it, rather than cut.
//!
//! [`Backlog::poll`] polls every queue, and then answers the first failure there
//! was. Where the store went away it handles no more of that batch, which costs
//! each message left a try.
//!
//! A host whose queue carries one body sends the event
//! [`Outgoing::envelope`] writes, and reads it back with [`Queues::open`];
//! it does with each delivery what its [`Verdict`] says, and keeps a
//! message set aside as a [`DeadLetter`].
//!
//! Where its dead letters are a queue of their own, [`DeadLetter::envelope`]
//! writes each: the event itself, with why it was set aside among its
//! extensions, so that moved back to its queue it is the message it was. A
//! body that is no event is the data of one of the type [`UNREAD`].
//!
//! What polls a backlog, or is woken by a queue's delivery, is the program's
//! own: nothing here starts a task or keeps a thread, so it runs wherever
//! a store and a clock do.
//!
//! With the `problem` feature, which is off by default, each error explains
//! itself as a `lunarlight_problem::Problem` under the application's code,
//! its own sentence the detail.
//!
//! A message is the application's, and may hold a person's address or a
//! credential. So nothing here prints one: the `Debug` of a delivery, a
//! sending and a dead letter shows the length of its message alone, and a
//! reason a handler gives has every credential in it withheld before it is
//! kept.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod backlog;
mod claims;
mod consumer;
mod event;
mod kept;
mod letters;
mod message;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod name;
mod once;
#[cfg(feature = "problem")]
mod problem;
mod queues;
mod sender;
mod table;
mod topic;
mod tries;

#[cfg(test)]
mod testing;

pub use backlog::{Backlog, Claim, DynBacklog, Polled};
pub use claims::Claims;
pub use consumer::{Consumer, Delivery, Handler, Handling, Received};
pub use event::{Envelope, MOST_MESSAGE_BYTES};
pub use kept::{KeptQueueError, KvQueue, MemoryQueue};
pub use letters::{Letters, Shelf};
pub use message::{
    DEAD_ASIDE, DEAD_ATTEMPTS, DEAD_QUEUE, DEAD_REASON, DeadLetter, Message, UNREAD, Unfit,
    Unreadable,
};
pub use name::{MOST_ID_BYTES, MOST_NAME_BYTES, MessageId, QueueName, QueueNameError};
pub use once::{Forgotten, MOST_DAYS, Once};
pub use queues::{Doubled, Queues, Unconsumed};
pub use sender::{DynSender, Outgoing, Queue, Sender, SenderError, SenderErrorKind};
pub use table::{NoVisibility, Outbox, Relayed, SqlQueue};
pub use topic::{Receivers, Topic};
pub use tries::{Aside, AsideKind, MOST_REASON_CHARS, STANDARD_TRIES, Verdict};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_cloudevents::{Error as EventError, Event};
/// Why a queue's name or a message's id was refused: `lunarlight-named`'s,
/// which every component holds a name it keeps to, so a caller names it
/// from the crate it configures.
pub use lunarlight_named::HeldKind;
/// How many times a message is tried and how far apart: `pace`'s, which a
/// workflow's step is tried by too, so a caller names it from the crate it
/// configures. [`STANDARD_TRIES`] are a queue's own.
pub use lunarlight_pace::Tries;
pub use lunarlight_pace::WorkError;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why a message is not sent, read or done into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

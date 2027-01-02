//! Layer 4, proof: a fake for every port, the conformance suites an
//! implementation of a port must pass, and the files a file format must give
//! back.
//!
//! A fake that each project writes for itself drifts from the port it stands
//! in for. Here there is one fake per port, and one way to declare the cases
//! every implementation of a port must pass, so stores and adapters of any
//! kind can be held to their contracts by the same mechanism.
//!
//! What is here:
//!
//! - A fake of every port of the layers below. [`StoppedClock`], [`StoppedTimer`],
//!   [`FakeRandom`], [`FakeSecrets`], [`FakeResolver`], [`FakeSeen`],
//!   [`FakeKv`], [`FakeBucket`], [`FakeFiles`], [`FakeObjects`] and
//!   [`FakeKept`] do what their port says, in memory, and [`FakeKept`] can
//!   be told to fail or to lose its writes to another process.
//!   [`FakePresence`] says whether the holder of a claim lives, and
//!   [`FakeCommands`] answers for a manager of programs.
//!   [`MeddledKv`] puts a test in the way of a store's calls: it fails
//!   them, lets another writer in, and keeps what was asked.
//!   [`LaggingKv`] is a store that answers old reads for a while, and
//!   [`FalselyCurrent`] one that says it does not.
//!   [`FakeSender`] keeps each message a queue is sent, [`FakeBacklog`] is a
//!   queue a program keeps itself, [`FakeInstances`]
//!   each instance of a workflow it is asked to start, and [`FakeJournal`]
//!   the record of each step. [`FakeAccounts`] and [`FakeAddresses`] hold
//!   who signs in, [`FakeContacts`] where a person is reached,
//!   [`FakeNotices`] keeps each notice a person is sent, and
//!   [`FakeTransport`] each mail it is handed.
//!   [`FakeSubscribers`] holds who is sent webhooks, and keeps what
//!   an application is told of them. [`FakeSamples`] selects from the series
//!   a test gives it, fails, or answers late or never. [`FakeFunction`] and
//!   [`FakeServe`] answer an invocation and a request as the test says,
//!   and keep what they were handed. [`FakeProvide`] answers what it is told
//!   when credentials are asked of it, and [`FakePieces`] is a body that
//!   arrives in the pieces it is given. [`FakeCrypto`] signs, verifies, seals
//!   and agrees keys with no cryptography in it, for the test of what
//!   stands around a signature, a sealed value or a push message.
//!   [`FakeScrub`] takes a credential out of a trace's attributes as the
//!   rules a redactor ships with do. [`FakeLinks`] makes a link to a file
//!   that says what was asked of it. [`FakeTokens`] lends a forge's API
//!   the tokens a test gives it, in turn, and [`FakeLog`] keeps each line a
//!   program writes. [`FakeDiscordBot`] and [`FakeSlackApp`] keep what a
//!   session of `lunarlight-gateway` hands them, and stop it where a test
//!   says. [`FakeCheck`] is a doctor's check that answers the finding it is
//!   made with, or never answers, and counts how often it was asked.
//!   [`ScriptedHttp`],
//!   [`ScriptedSql`] and [`ScriptedInfer`] stand in for what cannot be done
//!   there: each is told what it will be asked and what to answer, and its
//!   `finish` says where the two differed. [`ScriptedDatabase`] and [`ScriptedServer`] answer each
//!   statement as a test's script says, and keep each call they were
//!   asked. [`ScriptedHttp`] and [`FakeResolver`] can also answer late, on a
//!   [`StoppedTimer`], or never, and [`ScriptedHttp`] can be a host that is never
//!   reached: what a caller's deadline is tested against. [`ScriptedHttp`]
//!   refuses a request that no client sends, as every adapter refuses it.
//!   [`ScriptedDialer`] and [`ScriptedWebSockets`] make connections that
//!   speak as a test scripted, in order, [`ScriptedStream`] and
//!   [`ScriptedWebSocket`]: each answers late, never, or breaks off where
//!   it is told to, refuses TLS while bytes wait unread, and keeps a
//!   transcript of what was done over it with its secrets redacted.
//! - [`conformance`], which declares a suite and runs it, with the suites of the
//!   ports that have one.
//! - [`golden`], which reads every file of a directory with a format's reader,
//!   writes what was read, and asks for the same bytes back; and [`mutate`],
//!   which makes damaged copies of good files from a seed, and asks that a
//!   format refuses each or gives it back unchanged, and never panics. A format
//!   is a [`RoundTrip`] to both.
//! - [`inert`], the oracle that judges whether a message a chat profile of
//!   `lunarlight-markdown` wrote could mention anyone or lead anywhere it
//!   does not show, and the hostile texts a writer is judged over. It is
//!   handed a message as text and its profile as plain values, and, with
//!   the `markdown` feature, a `Message` and a `Profile` of the crate's.
//! - [`tables`], which holds the file a crate writes its constants into for
//!   its twins in other languages to read, and writes it anew when asked.
//! - [`live`], the gate before a test that reaches a real service: it runs
//!   where the variables it needs are set and its hosts reached, and is
//!   otherwise skipped, naming what was missing, or refused where the run
//!   must not skip. It reads a map it is handed, never the environment.
//! - [`exchange`], the answer a test hands a flow, the header it reads of
//!   what the flow asked and why a request was refused, a flow driven over
//!   answers scripted in turn ([`exchange::driven`]), and
//!   [`exchange::Each`], a flow that asks for pages in turn, for the test of
//!   what wraps a flow.
//! - [`answered`], and `lunarlight-port`'s
//!   [`poll_once`](lunarlight_port::poll_once), which poll a future once with a
//!   waker that does nothing: a future made of fakes answers at once, so a test
//!   needs no runtime. [`poll_with`] polls one with a waker of the test's, such
//!   as a [`Counted`] one, which says how often a wait woke it. [`a_turn`]
//!   gives every other future a turn, so calls to a fake that waits one before
//!   it answers take turns. And [`sendable`], which lets a future through only
//!   where it may move to another thread, as a port's futures may.
//! - [`hosted`], a suite run inside a host such as workerd, wasmtime or
//!   Spin: [`conforms_in_node!`] has `node` run a script of the crate's that
//!   starts the host and runs the suite there, and answers whether it wrote
//!   [`hosted::CONFORMS`]. A script that says nothing for two minutes, or
//!   runs for four, is ended with all it started. Inside the host,
//!   [`hosted::said`] is what the suite answers its script.
//! - `conformance::http_conformance`, with the `egress` and `http` features, the
//!   suite of every client that keeps an egress policy, over an `HttpPeer`: the
//!   client, the service it asks, and by `HeaderBytes` how it reads a header's
//!   byte past ASCII. A native adapter's test runs it against a service of its
//!   own. Inside a host that connects by itself `hosted::egress_conformance`, on
//!   a wasm target, runs it with what such a host cannot keep and refuses, and
//!   `hosted::streamed_conformance` holds a client that reads each body as it
//!   arrives to the same.
//! - `SilentHost`, with the `silent` feature, a port on loopback that takes
//!   connections and never answers one: what a client's time to open a
//!   connection is tested against, past TCP.
//! - `Program`, with the `program` feature, a program that a test starts,
//!   such as the command its own crate builds: with a pipe for each stream
//!   and no variable but those it is given.
//! - [`key`], a store's key written as its parts, [`pairs`], names and
//!   values each owned, [`named`], names each owned beside values as they
//!   are, and [`fits`], whether a `Display` fits a writer
//!   with room for so many bytes: the test of one that writes into another
//!   and hands on its error.
//! - [`escaping_secret`] and [`long_secret`], a secret's value with a sign
//!   of every way a format escapes text, and a long plain one; both as
//!   [`kept_secrets`]; and [`exposed`], the values of a list of secrets:
//!   what a check for a leak is built over.
//! - [`vectors`], which reads a component's shared vectors when its test
//!   runs, answers every case, and fails once, naming each that was answered
//!   otherwise, and reads and writes bytes in hex as a vector writes them.
//! - [`Seeded`], numbers that are the same in every run, for a test that
//!   tries many inputs.
//! - [`crc32`], the CRC-32 of bytes, told a bit at a time: the sum a test
//!   writes into a file it packs, and one a reader's own is held to.
//! - [`every_text`], every text of up to so many of a few pieces, the
//!   shortest first, for a test that tries all of a small space.
//! - [`schedule`], the schedule a test's jobs run on, on UTC's wall clock.
//! - [`Scratch`], a directory of one test's own, under a name drawn for it
//!   and made where nothing stood, so nothing an earlier run left is read
//!   as this one's, and removed when its last holder is dropped. It stands for
//!   a path within it or for one where nothing exists yet, and sweeps what
//!   processes that were killed left behind.
//!
//! Each component has a feature with its fakes. All of them are on by default, and
//! a project that tests one port turns the others off.
//!
//! This crate is only ever a dev-dependency. `lunarlight-arch` fails the
//! build if a crate ships it.
//!
//! A crate whose port is faked here tests with the fake from `tests/`, not from
//! a unit test. Cargo builds a crate a second time for its own unit tests, and
//! the port there is another type than the one the fake implements.
//!
//! # A new port
//!
//! A port is a public trait that asks for `Sync`, or for `Send` where it is a
//! connection (ADR-0002). One that is added to the layers below comes with
//! its fake here, called `Fake…`, `Scripted…` or `Stopped…`: `tests/ports.rs`
//! fails for each that has none.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(any(
    feature = "aws",
    feature = "aws-lambda",
    feature = "claim",
    feature = "crypto",
    feature = "daemon",
    feature = "egress",
    feature = "files",
    feature = "forge",
    feature = "http",
    feature = "llm",
    feature = "mailer",
    feature = "pace",
    feature = "promql",
    feature = "queue",
    feature = "signin",
    feature = "socket",
    feature = "store",
    feature = "webhook",
    feature = "webhook-sender",
    feature = "workflow"
))]
mod awaited;
#[cfg(feature = "store-spin")]
mod bucket;
#[cfg(feature = "doctor")]
mod check;
#[cfg(feature = "daemon")]
mod commands;
pub mod conformance;
mod crc;
#[cfg(feature = "crypto")]
mod crypto;
#[cfg(feature = "socket")]
mod dialer;
mod difference;
#[cfg(feature = "http")]
pub mod exchange;
mod failures;
#[cfg(feature = "files")]
mod files;
#[cfg(feature = "gateway")]
pub mod gateway;
pub mod golden;
#[cfg(any(
    feature = "aws",
    feature = "aws-lambda",
    feature = "claim",
    feature = "clock",
    feature = "crypto",
    feature = "daemon",
    feature = "egress",
    feature = "files",
    feature = "forge",
    feature = "gateway",
    feature = "http",
    feature = "llm",
    feature = "log",
    feature = "mailer",
    feature = "pace",
    feature = "promql",
    feature = "queue",
    feature = "rand",
    feature = "signin",
    feature = "socket",
    feature = "store",
    feature = "webhook-sender",
    feature = "workflow"
))]
mod held;
pub mod hosted;
#[cfg(feature = "http")]
mod http;
#[cfg(any(feature = "aws", feature = "forge"))]
mod in_turn;
pub mod inert;
#[cfg(feature = "llm")]
mod infer;
#[cfg(feature = "pace")]
mod kept;
mod key;
#[cfg(feature = "store")]
mod kv;
#[cfg(feature = "aws-lambda")]
mod lambda;
#[cfg(feature = "files")]
mod links;
pub mod live;
#[cfg(feature = "log")]
mod log;
#[cfg(feature = "mailer")]
mod mailer;
mod mix;
pub mod mutate;
#[cfg(feature = "files")]
mod objects;
#[cfg(feature = "http")]
mod pieces;
mod polled;
#[cfg(feature = "claim")]
mod presence;
#[cfg(feature = "program")]
mod program;
#[cfg(feature = "aws")]
mod provide;
#[cfg(feature = "queue")]
mod queue;
#[cfg(feature = "rand")]
mod random;
#[cfg(feature = "egress")]
mod resolver;
mod room;
mod round_trip;
#[cfg(feature = "promql")]
mod samples;
#[cfg(feature = "schedule")]
pub mod schedule;
mod scratch;
#[cfg(any(feature = "http", feature = "llm", feature = "store"))]
mod script;
#[cfg(feature = "trace")]
mod scrub;
#[cfg(feature = "secret")]
mod secrets;
#[cfg(feature = "webhook")]
mod seen;
mod sendable;
#[cfg(feature = "signin")]
mod signin;
#[cfg(feature = "silent")]
mod silent;
#[cfg(feature = "store-spin")]
mod spin_sql;
#[cfg(feature = "store")]
mod sql;
#[cfg(feature = "webhook-sender")]
mod subscribers;
#[cfg(feature = "tables")]
pub mod tables;
#[cfg(feature = "socket")]
mod talk;
mod texts;
#[cfg(feature = "clock")]
mod time;
#[cfg(feature = "forge")]
mod tokens;
pub mod vectors;
#[cfg(feature = "socket")]
mod websocket;
#[cfg(any(feature = "egress", feature = "http", feature = "promql"))]
mod when;
#[cfg(feature = "workflow")]
mod workflow;

#[cfg(test)]
mod testing;

#[cfg(feature = "store-spin")]
pub use bucket::FakeBucket;
#[cfg(feature = "doctor")]
pub use check::FakeCheck;
#[cfg(feature = "daemon")]
pub use commands::FakeCommands;
pub use crc::crc32;
#[cfg(feature = "crypto")]
pub use crypto::FakeCrypto;
#[cfg(feature = "socket")]
pub use dialer::{ScriptedDialer, ScriptedStream};
#[cfg(feature = "files")]
pub use files::{Fails, FakeFiles};
#[cfg(feature = "gateway")]
pub use gateway::{discord::FakeDiscordBot, slack::FakeSlackApp};
#[cfg(feature = "http")]
pub use http::{ScriptedHttp, received};
#[cfg(feature = "llm")]
pub use infer::ScriptedInfer;
#[cfg(feature = "pace")]
pub use kept::FakeKept;
pub use key::{key, named, pairs};
#[cfg(feature = "store")]
pub use kv::{FakeKv, FalselyCurrent, KvCall, LaggingKv, MeddledKv};
#[cfg(feature = "aws-lambda")]
pub use lambda::{FakeFunction, FakeServe};
#[cfg(feature = "files")]
pub use links::FakeLinks;
#[cfg(feature = "log")]
pub use log::FakeLog;
#[cfg(feature = "mailer")]
pub use mailer::FakeTransport;
pub use mix::Seeded;
#[cfg(feature = "files")]
pub use objects::FakeObjects;
#[cfg(feature = "http")]
pub use pieces::FakePieces;
pub use polled::{Counted, StillWaiting, a_turn, answered, poll_with, waited};
#[cfg(feature = "claim")]
pub use presence::FakePresence;
#[cfg(feature = "program")]
pub use program::Program;
#[cfg(feature = "aws")]
pub use provide::FakeProvide;
#[cfg(feature = "queue")]
pub use queue::{FakeBacklog, FakeSender};
#[cfg(feature = "rand")]
pub use random::FakeRandom;
#[cfg(feature = "egress")]
pub use resolver::FakeResolver;
pub use room::fits;
pub use round_trip::{RoundTrip, round_trip};
#[cfg(feature = "promql")]
pub use samples::FakeSamples;
pub use scratch::Scratch;
#[cfg(any(feature = "http", feature = "llm", feature = "store"))]
pub use script::ScriptError;
#[cfg(feature = "trace")]
pub use scrub::FakeScrub;
#[cfg(feature = "secret")]
pub use secrets::{FakeSecrets, escaping_secret, exposed, kept_secrets, long_secret};
#[cfg(feature = "webhook")]
pub use seen::FakeSeen;
pub use sendable::sendable;
#[cfg(feature = "signin")]
pub use signin::{FakeAccounts, FakeAddresses, FakeContacts, FakeNotices};
#[cfg(feature = "silent")]
pub use silent::SilentHost;
#[cfg(feature = "store-spin")]
pub use spin_sql::{ScriptedDatabase, ScriptedServer};
#[cfg(feature = "store")]
pub use sql::ScriptedSql;
#[cfg(feature = "webhook-sender")]
pub use subscribers::FakeSubscribers;
pub use texts::every_text;
#[cfg(feature = "clock")]
pub use time::{StoppedClock, StoppedTimer};
#[cfg(feature = "forge")]
pub use tokens::FakeTokens;
#[cfg(feature = "socket")]
pub use websocket::{ScriptedWebSocket, ScriptedWebSockets};
#[cfg(feature = "workflow")]
pub use workflow::{FakeInstances, FakeJournal};

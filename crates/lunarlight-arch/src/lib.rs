//! Tooling, outside the layers: the rules of a workspace of independent
//! crates in layers, held over its dependency graph and its sources.
//!
//! A rule that is only written down is kept until the first deadline. Each
//! rule in AGENTS.md is therefore a function here that names every place the
//! workspace breaks it, and a test that fails while any place is named:
//!
//! - [`graph`] reads what `cargo metadata` describes: the layering, the
//!   framework above it that nothing below names, the runtimes a core
//!   crate may not reach, the outside crates a layer or a row may name,
//!   and the crates that are only ever an optional or a development
//!   dependency.
//! - [`manifests`] reads every crate's `Cargo.toml`, and what lies beside
//!   it: a dependency declared outside `[workspace.dependencies]`, and a
//!   `clippy.toml` of a crate's own that the table does not allow, or that
//!   is not what [`clippy`] writes from the workspace's and the crate's row.
//! - [`lints`] reads the lints a manifest sets, for the crates that cannot
//!   inherit the root's: each sets every one of them as strictly.
//! - [`source`] reads every `src/` as tokens: lint suppressions, the ways
//!   library code may not stop the process, `unsafe`, a derive that would
//!   print a credential, and JSON a crate of the kit reads with
//!   `serde_json`'s own readers, past `json`'s reader of a stranger's text.
//! - [`shape`] reads the sources of the components for what keeps them
//!   alike where their users meet them: a core crate's root that denies an
//!   overflow, errors and kinds that are each shaped the same way, ports
//!   that are each written by the one macro, an error's quote that is
//!   withheld by the one type, a fixed bound that is named `MOST_…`, a
//!   `Limits` of the one shape every `Limits` has, a header that carries
//!   a credential written from `http`'s `Credential` alone, and a crate
//!   that hands on of the components only what its own public API names,
//!   listed once in its `lib.rs`, and in the framework none.
//! - [`vectors`] reads the shared test vectors, so every implementation is
//!   handed files of one format.
//! - [`kinds`] reads the table of components in `vectors/README.md`
//!   beside the vectors, each Rust runner and each component's schema: a
//!   row for every directory, and every kind of case it names that and no
//!   other.
//! - [`readers`] reads the numbers and the names of the vectors, so a
//!   reader in every language reads each alike.
//! - [`runners`] reads the Rust runner of each component's vectors, so no
//!   vector is passed over for not being listed or for having just been
//!   added, and each is read as testkit's one `Vector`.
//! - [`twins`] reads which crates have a package in another language, so
//!   each writes the constants its twin repeats into a `tables.json` a
//!   test of the twin reads, but the few that declare none.
//!
//! - [`readmes`] reads every crate's README beside its crate doc, which it
//!   is written from, and asks every package for one.
//! - [`umbrella`] reads the crates that carry components behind features,
//!   the umbrella crate and the bindings: each component they carry is on
//!   by default and in its layer's feature, and the umbrella carries and
//!   re-exports every component, has a part for each feature a
//!   component's crate makes optional, and names nothing else. Its lists
//!   are what [`umbrella::written`] writes from the table.
//! - [`spec`] reads the specification beside the table: its diagram of
//!   the layers, its table of twins and bindings, and the heading of each
//!   component's section name exactly the crates the table places, and say
//!   truly which have a package in another language; so do the tables of
//!   the page that sums the components up.
//! - [`scratch`] reads every test as tokens, so none names its scratch by
//!   its process's id, which a fresh runner hands out again.
//! - [`strays`] reads every test as tokens, so each that makes a scripted
//!   fake ends it with `finish`, or says it lets a stray be refused.
//! - [`twice`] reads every function's body in every crate, its locals
//!   renamed, so no function is written twice but those its list knows
//!   of, each with why, and the list only shrinks.
//! - [`versions`] reads every version written by hand, in a manifest, a
//!   `package.json`, a `composer.json`, its requirement of the extension
//!   built here, a `pyproject.toml` and the pins of our packages it
//!   requires, a constant of a TypeScript, Python, Go or Swift package, or
//!   what a page or a project to start from asks for a package of ours at,
//!   and holds each to the root manifest's.
//!
//! [`affected`] is no rule: it names what a change reaches, the crates, the
//! TypeScript packages and the vectors, so CI runs a push's
//! checks over what it can change and the nightly run over everything.
//!
//! A repository's other Cargo workspaces are read beside the root's, from
//! the list in the table, and [`workspace::unlisted`] names one that the
//! list leaves out.
//!
//! What a crate reaches is read from the graph cargo resolves for the whole
//! workspace, where a feature one crate turns on is on for all of them.
//!
//! A workspace whose binary turns on a runtime feature of a dependency its
//! core crates share opts in to [`Workspace::alone`], which reads what each
//! crate reaches when it is built alone, as an application that takes the
//! crate gets it; [`Workspace::alone_through`] with
//! [`Edges::NormalAndBuild`] follows its build-dependencies too.
//!
//! Every rule takes a [`Table`] and a [`Workspace`] and answers what it
//! found; none prints. The facts live in the table, whose shape is in
//! [`layout`]: Lunarlight's is [`table::TABLE`], and another workspace
//! hands the same rules a table of its own. This crate is no component:
//! nothing depends on it, and it is built for no wasm target.

#![forbid(unsafe_code)]

pub mod affected;
pub mod clippy;
pub mod graph;
pub mod kinds;
pub mod layout;
pub mod lints;
mod manifest;
pub mod manifests;
pub mod readers;
pub mod readmes;
pub mod runners;
pub mod scratch;
pub mod shape;
pub mod source;
pub mod spec;
pub mod strays;
pub mod table;
#[cfg(test)]
mod tables;
pub mod twice;
pub mod twins;
pub mod umbrella;
pub mod vectors;
pub mod versions;
mod walk;
pub mod workspace;

pub use layout::{Allows, Bans, Reach, Readme, Role, Row, Table};
pub use workspace::{Edges, ReadError, Workspace};

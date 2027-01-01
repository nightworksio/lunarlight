//! Moth's auth: the session and the bearer token of each request found
//! before its handler runs, and handed to it as arguments.
//!
//! Sign-in itself is a component, `lunarlight-signin`, which a program
//! takes with no crate of Moth: sessions, bearer tokens, access keys,
//! passwords, links, providers, passkeys, a second factor, the check of
//! where a request was sent from, the policies and every refusal. An
//! application names it for each of those, and this crate for joining it.
//!
//! What is here:
//!
//! - [`AppAuth`], through which an application admits bearer tokens,
//!   `app.bearers(bearers, verifier, clock, sessions, kv)`, access keys,
//!   `app.access_keys(keys, kv, clock)`, and sessions,
//!   `app.sessions(sessions, kv, clock)`, or
//!   `app.irrevocable_sessions(sessions, sealer, clock)` where no store of the
//!   application's promises a current read. It puts what each request it
//!   routes carries beside it, on every host alike: an extractor reads what
//!   a request holds and does not wait, so what has to wait for the store
//!   or a verifier is done before the handler runs.
//!   `app.access_tokens(access)` admits the tokens of an authorization
//!   server's, such as a company's sign-in server, as [`ApiAccess`] says,
//!   and answers the API's metadata (RFC 9728). `app.outbox(outbox)`
//!   sends what a sign-in put there once the request was answered.
//! - The arguments a handler takes: a [`Session`], a [`MaybeSession`] for a
//!   page anyone may see, a [`Bearer`], an [`AccessToken`] with the
//!   [`Scopes`] its route needs, [`SameOrigin`] for a request that
//!   changes something and [`SameOriginHeader`] for one whose body is read
//!   piece by piece, [`Unchecked`] for one that goes without either on
//!   purpose, an [`Allowed`] policy, a [`Callback`] for the
//!   browser that comes back from a provider, a [`Followed`] for the
//!   browser that followed a sign-in link, and an [`Outbox`] for what a
//!   password's work and a link's send.
//! - [`AccessKey`], the key a person made that a request carries, with the
//!   [`Scopes`] its route needs: `AccessKey<Writes>`, as
//!   `AccessToken<Writes>` is the sign-in server's.
//! - [`Asker`], who a policy's subject is read from a request as.
//! - [`Redirect`], the answer that sends a browser to a provider.
//! - [`AuthRefusal`], the engine's refusal as an application answers it:
//!   through its pipeline as each of the core's is, a problem document of
//!   the type `about:blank` or under the code the application names for it,
//!   with its challenge where a bearer token was asked for, and a line in
//!   the log. Each refusal of the engine converts into one, so a handler
//!   hands it on by `?`.
//! - [`AccessRefused`], why an access token does not let a request past,
//!   answered with the challenge that names the scopes the route needs and
//!   where the API says who issues its tokens.
//! - With the `testing` feature, which is off by default, `TestSession`: a
//!   session begun for a test in the store the application admits sessions
//!   from, and the actor a request of the core's `TestHost` is made as, so
//!   that a test acts as whoever is signed in through the application's own
//!   admission and guards.
//!
//! Each argument stands for the engine's type of its name, and is read and
//! handed to the engine as that is: a trait of the core's is written for a
//! type of this crate alone.
//!
//! # Mounted in an application
//!
//! The answer to a request whose token or session held is `Cache-Control:
//! private, no-store`, unless its handler writes another: what whoever
//! signed in is answered is theirs alone.
//!
//! A request that carries what was refused is answered with the refusal in
//! the handler's place.
//!
//! An application one of whose routes takes a [`Bearer`], an [`AccessToken`],
//! an [`AccessKey`] or a [`Session`], a [`MaybeSession`] and the subject of a
//! policy among them, and that admits none does not start: its start names the
//! route and which call of [`AppAuth`] it lacks. Nor does one of whose routes
//! needs a scope that no challenge can name.
//!
//! Nor does one with a route whose method changes something, a `POST` or a
//! `DELETE`, that takes a [`Session`] or a [`MaybeSession`] and none of
//! [`SameOrigin`], [`SameOriginHeader`] and [`Unchecked`]: a browser sends the
//! session's cookie with a request another site's page makes.
//!
//! A connection a host holds past the router reads them from its request's
//! extensions by [`Bearer::admitted`] and [`Session::admitted`].
//!
//! A sign-in, a second factor, a ceremony and a session's start are begun
//! and finished in a handler, which awaits them with the ports the
//! application's context holds. A half sign-in, whose second factor is
//! asked for still, is no session: a route that takes a [`Session`] refuses
//! it as it refuses a request with none.
//!
//! A feature crate is a part an application may leave out, so it names no
//! other feature crate, builds for both wasm32 targets, and reaches no
//! runtime. The one outside crate its row in the architecture table lists
//! is `http`, whose request it reads.
//!
//! The arguments of a sign-in at a provider, and access tokens, come with
//! the `oauth` feature, access keys with `access-key`, and the job that sweeps
//! what a sign-in keeps with `schedule`, each on by default. With the `problem` feature, on by
//! default as Moth's core has it, each refusal explains itself as a
//! `lunarlight_problem::Problem` under the application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "oauth")]
mod access;
#[cfg(feature = "access-key")]
mod access_key;
mod app;
mod bearer;
mod csrf;
mod magic;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod outbox;
mod policy;
#[cfg(feature = "problem")]
mod problem;
#[cfg(feature = "oauth")]
mod provider;
mod refused;
#[cfg(any(feature = "access-key", feature = "oauth"))]
mod scopes;
mod session;
#[cfg(any(test, feature = "testing"))]
mod test_session;

#[cfg(feature = "oauth")]
pub use access::{AccessRefused, AccessToken, ApiAccess};
#[cfg(feature = "access-key")]
pub use access_key::AccessKey;
#[cfg(feature = "schedule")]
pub use app::SWEEP_JOB;
pub use app::{AdmitError, AppAuth};
pub use bearer::Bearer;
pub use csrf::{SameOrigin, SameOriginHeader, Unchecked};
pub use magic::Followed;
pub use outbox::Outbox;
pub use policy::{Allowed, Asker};
#[cfg(feature = "oauth")]
pub use provider::{Callback, Redirect};
pub use refused::AuthRefusal;
#[cfg(any(feature = "access-key", feature = "oauth"))]
pub use scopes::Scopes;
pub use session::{MaybeSession, Session};
#[cfg(feature = "testing")]
pub use test_session::TestSession;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused access token into its reader's language, and why it does not
/// admit a credential in a second way.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

/// Every catalog a refusal of a sign-in or of an access token is told by, for
/// an application to add each of: `lunarlight-said`'s holds what several
/// crates say alike, such as a host that gave no random bytes.
#[cfg(feature = "oauth")]
pub const CATALOGS: [[(&str, &str); 3]; 3] = [
    lunarlight_said::MESSAGES,
    lunarlight_signin::MESSAGES,
    MESSAGES,
];

/// Every catalog a refusal of a sign-in is told by, for an application to add
/// each of: `lunarlight-said`'s holds what several crates say alike, such as
/// a host that gave no random bytes.
#[cfg(not(feature = "oauth"))]
pub const CATALOGS: [[(&str, &str); 3]; 2] =
    [lunarlight_said::MESSAGES, lunarlight_signin::MESSAGES];

#[cfg(test)]
mod testing;

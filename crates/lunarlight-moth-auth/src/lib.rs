//! Moth's auth: bearer tokens checked by `token`, sign-in by a password
//! hashed by `crypto`, by a link whose token `token` signs, by OAuth and
//! `OpenID` Connect through `oauth` and `webhook`'s ID tokens, and by
//! passkeys through `webauthn`, and sessions in a cookie of `http`'s,
//! with a CSRF check on every request that changes something.
//!
//! Each is a component's work, wired into an application here. A feature
//! crate is a part an application may leave out, so it names `moth` and the
//! components and no other feature crate, builds for both wasm32 targets,
//! and reaches no runtime. The one outside crate its row in the
//! architecture table lists is `http`, whose headers it reads and whose
//! answers it writes.
//!
//! # What is here
//!
//! - [`Sessions`]: a session in a cookie, `__Host-session` unless the
//!   application names another, `Secure`, `HttpOnly` and `SameSite=Lax`.
//!   The cookie holds an opaque id of 256 random bits, and the session is
//!   kept in the application's `Kv` under the id's SHA-256. A sign-in
//!   begins a session under a new id and ends the one the browser carried,
//!   so an id planted before it, or copied, is not the one the person is
//!   signed in under, and [`Sessions::rotate`] does the same for a session
//!   whose rights change. A session is ended once it is left unused for
//!   its idle time, or is older than its absolute lifetime.
//!   [`Sessions::end_all`] ends every session of one subject at once, and
//!   [`Sessions::end_others`] every one but the caller's, by an epoch the
//!   store keeps for each subject and each session is begun under.
//! - [`Csrf`]: the check that a request which changes something was sent
//!   from the application's own pages: the browser's `Sec-Fetch-Site` and
//!   `Origin` first, and the synchronizer token of the session's forms for
//!   a request that says neither.
//! - [`Bearers`]: bearer tokens of `lunarlight-token`, made for a purpose
//!   under the application's keys. [`AppAuth::bearers`] holds each to its
//!   subject's sessions, at the cost of a read of the store: one issued
//!   no later than they were last all ended is refused, so a password
//!   reset ends an account's tokens too. [`AppAuth::bearers_outliving_resets`]
//!   admits tokens without the store, for those no reset is to end.
//! - [`Passwords`]: sign-in by an address and a password. An account is
//!   asked for, signed in to, and its password changed, each through the
//!   application's own [`Accounts`]; a password is reset, and an address
//!   verified, by a link whose token is kept as its SHA-256, lasts for a
//!   time and is taken once; and what a person is sent goes through the
//!   application's [`Sender`]. A guess is held to a limit for each
//!   address, and no answer says whether an address has an account. A
//!   reset ends every session of the account, and a change every one but
//!   the session it was made in.
//! - [`MagicLinks`]: sign-in by a link sent to an address, with no
//!   password. Who may sign in is the application's to say, through its
//!   [`Addresses`]. Asking answers the same whether the address signs
//!   anybody in or not, and is held to a limit for each address and each
//!   client. The link is addressed at the application's own callback and
//!   carries a token of `lunarlight-token`'s made for this purpose alone,
//!   which lasts [`MAGIC_LASTS`] unless the application says and is spent
//!   as it is followed. Its mail is the application's words, a
//!   [`LinkMail`], the link escaped in its HTML part, and goes through
//!   the application's [`Sender`]. Following it begins a session as every
//!   sign-in does, in whichever browser it is followed in. A link that
//!   can no longer be used is refused the same whatever the reason,
//!   which its [`Unusable`] names for the log alone.
//! - [`Provider`]: sign-in by OAuth and `OpenID` Connect, its state, its
//!   PKCE verifier and its nonce kept in the store and answered once, its
//!   ID token checked by `lunarlight-webhook`'s rules, with the provider's
//!   keys handed over or kept by `lunarlight-oauth`; a device's sign-in
//!   (RFC 8628); and a token revoked once the person signs out.
//! - [`Passkeys`]: registration and sign-in by passkey through
//!   `lunarlight-webauthn`, each ceremony kept in the store and answered
//!   once.
//! - [`Policy`]: who may do what to which thing, a rule of the
//!   application's in one place, which a test asks with no request. A
//!   handler names the policy it needs as an [`Allowed`] argument and
//!   asks it of the thing it found: one denied is `403`, and one hidden
//!   is `404`, answered as a thing that is not there is.
//! - [`AuthRefusal`]: every refusal, its own kind with its own status,
//!   handed to the core as a `lunarlight_moth::FeatureRefusal` and
//!   answered through the application's pipeline as each of the core's
//!   is: a problem document, of the type `about:blank` or under the code
//!   the application names for it, with its challenge where a bearer token
//!   was asked for, and a line in the log; with the `problem` feature, on
//!   by default, each explains itself as a `lunarlight_problem::Problem`
//!   under a code of the application's.
//! - With the `testing` feature, which is off by default, `TestSession`: a
//!   session begun for a test in the store the application admits sessions
//!   from, and the actor a request of the core's `TestHost` is made as, so
//!   that a test acts as whoever is signed in through the application's own
//!   admission and guards.
//!
//! # Mounted in an application
//!
//! An extractor reads what a request holds and does not wait, so what has
//! to wait for the store or a verifier is done before the handler runs: the
//! application admits bearer tokens and sessions through [`AppAuth`], which
//! puts what each request it routes carries beside it, on every host alike.
//!
//! A handler takes it by the extractors here: a [`Session`], a
//! [`MaybeSession`] for a page anyone may see, a [`Bearer`], [`SameOrigin`]
//! for a request that changes something, an [`Allowed`] policy, a
//! [`Callback`] for the browser that comes back from a provider, and a
//! [`Followed`] for the browser that followed a sign-in link.
//!
//! A request that carries what was refused is answered with the refusal in
//! the handler's place. An application one of whose routes takes a
//! [`Bearer`] or a [`Session`], a [`MaybeSession`] and the subject of a
//! policy among them, and that admits none does not start: its start names
//! the route and which call of [`AppAuth`] it lacks.
//!
//! A connection a host holds past the router reads them from its request's
//! extensions by [`Bearer::admitted`] and [`Session::admitted`].
//!
//! A sign-in, a ceremony and a session's start are begun and finished in a
//! handler, which awaits them with the ports the application's context
//! holds.
//!
//! # Sign-in by a link
//!
//! Asking for a link answers the same whether the address signs anybody
//! in or not, and the same work is done for both. The address and the
//! client are counted against their limits, the application's
//! [`Addresses`] is asked whose the address is, a token is signed and the
//! mail is written. For an address nobody signs in by, the token and the
//! mail are then let go, and nothing is sent.
//!
//! What is not made equal is the application's own: how long its
//! [`Addresses`] takes to find somebody or nobody, and how long its
//! [`Sender`] takes to send. A sender that hands the mail to a queue and
//! answers at once keeps the two alike.
//!
//! Nothing binds a link to the browser that asked for it: a mail is read
//! on another device as often as not, and the link opens there. It proves
//! that whoever follows it reads the mail of its address, within its
//! minutes, once.
//!
//! So the request that opens a link is one another site can send, and no
//! cookie and no check of [`Csrf`] holds it off: it is a `GET` that
//! carries neither. Nobody else's account is opened by it, since nobody
//! else holds the token.
//!
//! What it allows is a sign-in the person did not ask for. Somebody asks
//! for a link to their own address and has another person's browser
//! follow it, and that person then works in an account that is not
//! theirs.
//!
//! An application holds that off by what its callback does:
//!
//! - Its `GET` signs nobody in. It reads the link with
//!   [`MagicLinks::check`], which spends nothing, and shows a page that
//!   names the account and asks. The page's form posts the token back,
//!   and that request, held to the application's own pages by
//!   [`SameOrigin`], calls [`MagicLinks::open`]. A mail scanner or a
//!   browser that fetches the link ahead of its reader then spends no
//!   link either.
//! - A browser that carries a session of another subject is asked before
//!   that session is ended, as every sign-in ends the one the browser
//!   carried.
//! - The page is answered with `Referrer-Policy: no-referrer`, and the
//!   answer to the post sends the browser on to an address with no token
//!   in it.
//!
//! # What is kept, and where
//!
//! A sign-in by a provider, a device's sign-in and a passkey ceremony each
//! keep what the browser is not given, in the store and never in a cookie,
//! under a random token a cookie of its own names: `__Host-sign-in`,
//! `__Host-device` and `__Host-passkey`.
//!
//! A link that resets a password or verifies an address keeps what it
//! opens under the token the link carries, and no cookie names it: the
//! link is followed in whichever browser its mail is read in.
//!
//! A link that signs a person in keeps nothing while it waits: its token
//! says what it is for and until when. Once it is followed, the SHA-256
//! of its token is kept with the second its time is up, so that it opens
//! nothing twice.
//!
//! So what comes back is taken from the browser that began it alone, and
//! once: a replayed answer finds nothing. Every record is kept below
//! [`PREFIX`] unless the application names another prefix, under the
//! SHA-256 of the token that names it.
//!
//! The store's `Kv` keeps a record until it is removed. A session or a
//! flow whose time is up is removed when it is next presented; one never
//! presented again stays until the application clears its prefix.
//!
//! The epoch of a subject's sessions is kept under the SHA-256 of the
//! subject, once its sessions were first ended, and is never removed: a
//! store that lost it would admit the sessions it ended.
//!
//! Every secret is a `lunarlight_secret::Secret`, and no type here prints
//! one: a cookie's value, a state, a verifier, a nonce, a code and a token
//! are each shown redacted.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod app;
mod bearer;
mod cookie;
mod csrf;
mod device;
mod flow;
mod kept;
mod limited;
mod link;
mod magic;
mod passkey;
mod password;
mod policy;
#[cfg(feature = "problem")]
mod problem;
mod provider;
mod refused;
mod session;
#[cfg(any(test, feature = "testing"))]
mod test_session;

pub use app::AppAuth;
pub use bearer::{Bearer, Bearers};
pub use csrf::{CSRF_FIELD, CSRF_HEADER, Csrf, SameOrigin};
pub use device::{DEVICE_COOKIE, DeviceBegun, Polled};
pub use flow::FLOW_LASTS;
pub use magic::{
    Addresses, DynAddresses, FEWEST_MAGIC_LASTS, Followed, LINK_MARK, Letter, LinkMail, LinkPorts,
    MAGIC_LASTS, MAGIC_PARAMETER, MAGIC_PURPOSE, MOST_MAGIC_LASTS, MagicLinks, Unusable,
};
pub use passkey::{Asked, PASSKEY_COOKIE, PasskeyRegistered, PasskeySignedIn, Passkeys};
pub use password::{
    Account, Accounts, DynAccounts, DynSender, MOST_ADDRESS, Notice, PasswordPorts, Passwords,
    RESET_LASTS, Recorded, Sender, Unkept, Unsent, VERIFY_LASTS,
};
pub use policy::{Allowed, Asker, Policy, Ruling};
pub use provider::{Callback, Provider, Redirect, SIGN_IN_COOKIE, SignedIn};
pub use refused::AuthRefusal;
pub use session::{ABSOLUTE, IDLE, MaybeSession, SESSION_COOKIE, Session, Sessions, Started};
#[cfg(feature = "testing")]
pub use test_session::TestSession;

/// The first part of the key of every record this crate keeps in the
/// store, unless the application names another.
pub const PREFIX: &str = "auth";

#[cfg(test)]
mod testing;

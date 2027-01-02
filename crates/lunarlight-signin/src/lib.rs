//! Layer 3, edges: who a request is from. Sessions in a cookie, bearer
//! tokens and access keys, sign-in by a password, by a link, at a provider
//! and by a passkey, a second factor, the check that a request was sent by
//! the application's own pages, and who may do what.
//!
//! What each speaks is a component's of its own, which a program takes
//! without this one: a password's hash is `crypto`'s, a session's id and
//! its time `session`'s, a signed token `token`'s, OAuth `oauth`'s, an ID
//! token `openid`'s and a passkey's ceremony `webauthn`'s.
//!
//! This crate keeps what they need between two requests, in the program's
//! store, and ends together what one person holds: a password reset ends
//! their sessions, their bearer tokens and their links.
//!
//! It reads a request as the `http` crate's `HeaderMap` and answers with
//! its `SetCookie`s, so it stands behind any server that speaks those.
//!
//! ```
//! use http::{HeaderMap, HeaderValue, Response};
//! use lunarlight_signin::Sessions;
//! use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, answered};
//!
//! let (kv, clock, random) = (FakeKv::default(), StoppedClock::default(), FakeRandom::seeded(7));
//! let sessions = Sessions::new();
//!
//! // Whoever is about to sign in is named before anything of them is judged.
//! let proving = answered(sessions.proving(&kv, "account-7"))??;
//!
//! // Once it held they have a session begun, and the answer sets its cookie.
//! let (nobody, proven) = (HeaderMap::new(), proving.held());
//! let started = answered(sessions.start(&kv, &random, &clock, &nobody, &proven))??;
//! let mut response = Response::new(());
//! started.set(&mut response)?;
//!
//! // The browser's next request carries it back.
//! let cookie = started.cookie();
//! let pair = format!("{}={}", cookie.name(), cookie.value().expose());
//! let mut headers = HeaderMap::new();
//! headers.insert("cookie", HeaderValue::from_str(&pair)?);
//! let session = answered(sessions.load(&kv, &clock, &headers))??;
//! assert_eq!(session.ok_or("a session is kept")?.subject(), "account-7");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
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
//!   under the application's keys, and of the issuer and for the audience it
//!   names, checked without the store.
//!   [`Sessions::still`] then holds one to its subject's sessions, at the
//!   cost of a read: one issued no later than they were last all ended is
//!   refused, so a password reset ends an account's tokens too.
//! - [`Passwords`]: sign-in by an address and a password. An account is
//!   asked for, signed in to, and its password changed, each through the
//!   application's own [`Accounts`]; a password is reset, and an address
//!   verified, by a link whose token is kept as its SHA-256, lasts for a
//!   time and is taken once; and what a person is sent is put in an
//!   [`Outbox`]. A guess, an account asked for and a
//!   reset are held to a limit for each address and each client,
//!   and no answer says whether an address has an account. A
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
//!   [`LinkMail`], the link escaped in its HTML part, and is put in an
//!   [`Outbox`]. Following it begins a session as every
//!   sign-in does, in whichever browser it is followed in. A link that
//!   can no longer be used is refused the same whatever the reason,
//!   which its [`Unusable`] names for the log alone.
//! - [`Outbox`]: what a person is sent, held until whoever asked was
//!   answered, and then sent through the application's [`Notices`]. Nothing
//!   here takes another sender, so no answer waits for a mail and says by its
//!   time whether an address has an account.
//! - [`SecondFactor`]: a sign-in confirmed by a code of an authenticator
//!   app, or by a recovery code. A first factor that held begins a half
//!   sign-in where the account has a second, which is no session and opens
//!   nothing but this step; a code that holds begins the session. A code is
//!   taken once, tries are counted by account, the secret is sealed for its
//!   account, and an app is the account's factor once a first code of it was
//!   given.
//! - [`Provider`]: sign-in by OAuth and `OpenID` Connect, its state, its
//!   PKCE verifier and its nonce kept in the store and answered once, its
//!   ID token checked by `lunarlight-openid`'s rules, with the provider's
//!   keys handed over or kept by `lunarlight-oauth`; the claims an ID token
//!   lacks asked of its `UserInfo` endpoint, as a [`UserInfo`] of the ID
//!   token's subject alone; a device's sign-in (RFC 8628); and a token
//!   revoked once the person signs out.
//! - [`IrrevocableSessions`] and [`ReplayableProvider`]: a session and a
//!   sign-in at a provider that the browser's own cookie holds, sealed under
//!   the application's [`CookieKeys`], for an application whose store promises
//!   no current read. Each is named for [what is lost](#without-such-a-store).
//! - [`Passkeys`]: registration and sign-in by passkey through
//!   `lunarlight-webauthn`, each ceremony kept in the store and answered
//!   once.
//! - [`Policy`]: who may do what to which thing, a rule of the
//!   application's in one place, which a test asks with no request. An
//!   [`Allowed`] is made for who asks and asks it of the thing that was
//!   found: one denied is `403`, and one hidden is `404`, refused as a
//!   thing that is not there is.
//! - [`AccessKeys`]: keys people make for a script or a service that acts
//!   for them, each with a name, scopes, an expiry and a last use, shown
//!   once, listed and revoked, and kept as its SHA-256. Its mark and its
//!   check let a scanner of secrets find a leaked one, and a [`Maker`] gives
//!   a key no scope they do not have.
//! - [`AccessKey::granted`]: the scopes a route asks of a key. One that
//!   lacks a scope is `403`, with the challenge of RFC 6750 that names what
//!   is asked for.
//! - [`SignInError`]: every refusal, its own kind with its own status,
//!   its sentence, the component's reason for the log, its challenge where
//!   a bearer token was asked for, its `Retry-After` where waiting helps,
//!   and what to tell the person.
//!
//! # Taken in parts
//!
//! Four parts bring a component or a crate that the rest needs none of,
//! and each is a feature, on by default: `password` the hashing of
//! `crypto`'s `password`, `oauth` the sign-in at a provider, `passkey` the
//! passkeys, and `access-key` the keys people make.
//!
//! A program that signs in one way turns the defaults off and names that one;
//! sessions, bearer tokens, links, a second factor, the check of a request's
//! origin and policies are there whatever it names.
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
//! Nothing is sent before the answer: the mail is put in an [`Outbox`],
//! which holds it until the application has answered. Where the outbox is
//! full the mail is let go of and the answer is the same. What is left to
//! the application is how long its [`Addresses`] takes to find somebody or
//! nobody.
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
//!   [`Csrf::check`], calls [`MagicLinks::open`]. A mail scanner or a
//!   browser that fetches the link ahead of its reader then spends no
//!   link either.
//! - A browser that carries a session of another subject is asked before
//!   that session is ended, as every sign-in ends the one the browser
//!   carried.
//! - The page is answered with `Referrer-Policy: same-origin`, which tells
//!   no other site its address and leaves its form an `Origin`, and the
//!   answer to the post sends the browser on to an address with no token
//!   in it.
//!
//! # Who proved who they are
//!
//! A session is begun for a [`Proven`] and for nobody else: a subject whose
//! sessions' number was read before anything of them was judged. A password
//! reset moves that number on. So a session begun for what was judged under
//! the old password is ended by the reset, however late it is begun.
//!
//! [`Passwords::prove`], [`MagicLinks::prove`] and
//! [`Passkeys::finish_authentication`] each answer one. For a person a
//! provider signed in, and for whoever just made their account, the
//! application asks [`Sessions::proving`] for a [`Proving`] and says with
//! [`Proving::held`] that what was asked of them held.
//!
//! # A second factor
//!
//! [`Passwords::prove`] and [`MagicLinks::prove`] say who proved who they are
//! by a password or a link and sign nobody in. [`SecondFactor::begin`] takes
//! it from there: it begins a session where the account has no second factor,
//! and a half sign-in where it has one, which [`SecondFactor::answer`] or
//! [`SecondFactor::recover`] turns into a session under an id drawn then.
//!
//! A passkey stands beside it and asks for none of it. One whose
//! authenticator checked the person, by a fingerprint or a PIN, is two
//! factors in one, and is not phished, as it answers its own origin alone;
//! a code of an app is typed into whichever page asks. So
//! [`SecondFactor::begin_with_passkey`] begins a session for one that
//! verified the person, and a half sign-in for one that did not.
//!
//! No other way in passes a second factor by. [`Sessions::start`], which a
//! password's, a link's and a provider's sign-in end in, refuses an account
//! that has one, so a route that forgets to ask for the code signs nobody in.
//! [`SecondFactor::waive`] is the one way past it, for a sign-in that was of
//! two factors elsewhere, and is named so that it is found.
//!
//! # A change to an account
//!
//! A person is told of each change to what their account is proven by, at an
//! address the application knew before it (NIST SP 800-63B, section 4.6): a
//! password changed or reset, a passkey registered, an app enrolled or turned
//! off, new recovery codes, one that was used, and an access key made.
//! Whoever did not make the change learns of it there.
//!
//! They are told as well where a hundred wrong codes turned their app off:
//! whoever tried those had their password.
//!
//! [`Contacts`] says where each is reached, which [`AccountContacts`] does for
//! an application that has [`Accounts`], and is asked before anything is
//! changed; the [`Notice`] goes out through the [`Outbox`].
//!
//! A session somebody else took is not to make such a change. A second
//! factor's and an access key made in a session ask for a sign-in of minutes
//! ago by themselves, and a password's for the password. So does a passkey
//! added by [`Passkeys::finish_adding`]; [`Passkeys::finish_sign_up`] asks for
//! none, and is for the account a sign-up makes.
//!
//! A route that changes an address asks for one with
//! [`Session::signed_in_within`]. A link sent to the address before, to reset a
//! password or to sign in, opens nothing from then on.
//!
//! A session signed out of, or ended by a reset, while a request of it is under
//! way makes no such change either: [`Sessions::stands`] is asked just before
//! one is kept.
//!
//! A sign-out that comes while the session is begun again, before the browser was
//! handed the new id, ends the session it was begun as: the old record gives way
//! to a mark that names the new one's hash, and is followed for five minutes.
//! Sign a person out by [`Sessions::sign_out`], which reads the request's cookie
//! itself: a route that asks for a session refuses that sign-out.
//!
//! # In whose language
//!
//! A notice is sent once the request that led to it was answered, so it takes
//! the language along: the one the application keeps of whoever it is for, on
//! their [`Account`] or in the [`Contact`] its [`Contacts`] answer.
//!
//! Where it keeps none, a link is in the one of the request that asked for it, which
//! [`Outbox::read_in`] is told of, and a notice of something done is in whichever
//! the application's sender words first: who did it may be an intruder, and is
//! not to choose the language of the warning. None is guessed from an address.
//!
//! [`Notice::language`] says which it is, and [`MagicLinks::also`] words the
//! mail of a link in another.
//!
//! A refusal is a message of this crate's catalog, [`MESSAGES`], by its
//! [`sentence`](SignInError::sentence) and what it
//! [`explained`](SignInError::explained).
//!
//! # The store it asks for
//!
//! Whoever signed out, whose key was revoked or who turned a second factor on
//! is known by what the store answers. One that answers what was there before
//! the last write would let them in still, for as long as it lags.
//!
//! So each call here asks for a store that is
//! [`Current`](lunarlight_store::Current) beside [`Kv`](lunarlight_store::Kv),
//! as an adapter is where its store promises it. An application that hands over
//! one that lags, a Fastly KV store or a branch on GitHub, does not compile:
//!
//! ```compile_fail,E0277
//! use http::HeaderMap;
//! use lunarlight_signin::Sessions;
//! use lunarlight_testkit::{LaggingKv, StoppedClock};
//!
//! async fn admitted(headers: &HeaderMap) {
//!     let (kv, clock) = (LaggingKv::new(1), StoppedClock::default());
//!     drop(Sessions::new().load(&kv, &clock, headers).await);
//! }
//! ```
//!
//! # Without such a store
//!
//! An application that has no such store signs people in at a provider all the
//! same, by a [`ReplayableProvider`], and keeps them signed in by
//! [`IrrevocableSessions`]. What each would keep is sealed in a cookie: the
//! browser that carries it cannot read it or change it, and it opens for this
//! application, this purpose and this provider alone.
//!
//! What holds as it does over a store: a session's time, counted from its
//! sign-in; its form's token, so [`Csrf`] judges it alike; the state, the PKCE
//! verifier and the nonce of a sign-in, so that one begun in another browser is
//! not finished in this one; and the time a sign-in lasts.
//!
//! What does not, as nothing remembers it:
//!
//! | Over a store | In a cookie |
//! |---|---|
//! | a session is ended by a sign-out | the browser's cookie is taken away, and a copy of it signs in until its time is up |
//! | all of a subject's are ended at once, as a reset does | none is, but everybody's by replacing the key |
//! | a session ends where it is left unused | it ends at its time alone, an hour unless the application says and a day at most |
//! | a session is begun again under a new id | the older cookie stays good beside the new one |
//! | the browser's answer is taken once | it may be sent again, and the provider refuses the code it redeemed |
//! | a device's page asks as often as the provider allows | a page that sends an older cookie again asks sooner |
//! | a subject with a second factor is asked for it | nobody knows of one: whoever begins the session asks |
//!
//! So take the store where there is one. A password, a link, a passkey, a
//! second factor and an access key are each kept in it, and none of them has a
//! form without.
//!
//! A cookie holds 4,096 bytes with its name and its attributes, and a browser
//! lets go of a longer one with no word of it. One that would be longer is
//! refused as [`SignInError::Overfull`], and nobody is told that they are
//! signed in.
//!
//! To replace the key, name the old one with [`CookieKeys::sealed_before`] for
//! as long as a session lasts, and then no more. Where the old key leaked, do
//! not name it: whoever has it writes a session of anybody.
//!
//! # What is kept, and where
//!
//! A sign-in by a provider, a device's sign-in and a passkey ceremony each
//! keep what the browser is not given, in the store and never in a cookie,
//! under a random token a cookie of its own names: `__Host-sign-in`,
//! `__Host-device` and `__Host-passkey`. A half sign-in is kept alike, and
//! `__Host-second-factor` names it.
//!
//! A link that resets a password or verifies an address keeps what it
//! opens under the token the link carries, and no cookie names it: the
//! link is followed in whichever browser its mail is read in.
//!
//! A link that signs a person in is kept under the SHA-256 of its token, with
//! the address it was sent to, and is removed as it is followed, so that it
//! opens nothing twice. It opens nothing either once that address signs its
//! subject in no more.
//!
//! So what comes back is taken from the browser that began it alone, and
//! once: a replayed answer finds nothing. Every record is kept below
//! [`PREFIX`] unless the application names another prefix, under the
//! SHA-256 of the token that names it.
//!
//! The store's `Kv` keeps a record until it is removed. A session or a
//! flow whose time is up is removed when it is next presented, and one never
//! presented again by [`Sessions::sweep`] alone. Anybody begins such records, by
//! asking for a reset or a sign-in, so sweep each hour, or each day at the
//! least.
//!
//! Never clear the prefix itself. It holds the second factors, with which gone a
//! password alone signs in, and the epochs below, with which gone each session a
//! reset ended is one again.
//!
//! The epoch of a subject's sessions is kept under the SHA-256 of the
//! subject, once its sessions were first ended, and is never removed: a
//! store that lost it would admit the sessions it ended.
//!
//! A second factor and an access key are kept until they are turned off or
//! revoked: the factor under the SHA-256 of its account's subject, its
//! secret sealed and its recovery codes as hashes, and the key under its own
//! SHA-256, listed under its holder's.
//!
//! Every secret is a `lunarlight_secret::Secret`, and no type here prints
//! one: a cookie's value, a state, a verifier, a nonce, a code and a token
//! are each shown redacted.
//!
//! With the `problem` feature, which is off by default, each refusal
//! explains itself as a `lunarlight_problem::Problem` under the
//! application's code.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so any
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

#[cfg(feature = "access-key")]
mod access_key;
mod account;
mod bearer;
mod contacts;
mod cookie;
mod csrf;
#[cfg(feature = "oauth")]
mod device;
mod drawn;
mod flow;
mod kept;
mod kind;
mod limited;
mod link;
mod magic;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod notice;
mod outbox;
#[cfg(feature = "passkey")]
mod passkey;
#[cfg(feature = "password")]
mod password;
mod policy;
#[cfg(feature = "problem")]
mod problem;
mod proven;
#[cfg(feature = "oauth")]
mod provider;
mod refused;
#[cfg(feature = "oauth")]
mod replayable;
#[cfg(feature = "access-key")]
mod scope;
mod sealed;
mod second_factor;
mod session;
mod sweep;

#[cfg(feature = "access-key")]
pub use access_key::{
    AccessKey, AccessKeys, FEWEST_MARK, KEY_CHECK_DIGITS, KEY_DIGITS, KEY_TOUCH, KeyFault,
    KeyPorts, ListedKey, MOST_KEY_LASTS, MOST_KEY_NAME, MOST_KEYS, MOST_MARK, MadeKey, Maker,
    NewKey, Unmade,
};
pub use account::{Account, Accounts, AccountsError, DynAccounts, MOST_ADDRESS, NewHash};
pub use bearer::{Bearer, Bearers};
pub use contacts::{AccountContacts, Contact, Contacts, DynContacts};
pub use cookie::set_cookie;
pub use csrf::{CSRF_FIELD, CSRF_HEADER, Csrf};
#[cfg(feature = "oauth")]
pub use device::{DEVICE_COOKIE, DeviceBegun, Polled};
pub use flow::FLOW_LASTS;
pub use magic::{
    Addresses, DynAddresses, FEWEST_MAGIC_LASTS, Followed, LINK_MARK, Letter, LinkMail, LinkPorts,
    MAGIC_LASTS, MAGIC_PARAMETER, MAGIC_PURPOSE, MOST_MAGIC_LASTS, MagicLinks, Unusable,
};
pub use notice::{DynNotices, Notice, Notices, NoticesError};
pub use outbox::{Lost, MOST_NOTICES_WAITING, Outbox, WhyLost};
#[cfg(feature = "passkey")]
pub use passkey::{
    Asked, PASSKEY_COOKIE, PasskeyPorts, PasskeyRegistered, PasskeySignedIn, Passkeys,
};
#[cfg(feature = "password")]
pub use password::{PasswordPorts, Passwords, RESET_LASTS, VERIFY_LASTS};
pub use policy::{Allowed, Policy, Ruling};
pub use proven::{Proven, Proving};
#[cfg(feature = "oauth")]
pub use provider::{Callback, Provider, Redirect, SIGN_IN_COOKIE, SignedIn, UserInfo};
pub use refused::SignInError;
#[cfg(feature = "oauth")]
pub use replayable::{ReplayablePolled, ReplayableProvider};
#[cfg(feature = "access-key")]
pub use scope::is_scope;
pub use sealed::{CookieKeys, FEWEST_SEALING_BYTES};
pub use second_factor::{
    ENROL_LASTS, Enrolled, Enrolling, FACTOR_COOKIE, FactorHeld, FactorKept, FactorPorts,
    HALF_LASTS, HalfSignedIn, MOST_WRONG, RECOVERY_BYTES, RECOVERY_CODES, RecoveryCodes,
    SecondFactor, SignInStep,
};
pub use session::{
    FRESH, IRREVOCABLE_LASTS, IrrevocableSessions, MOST_IRREVOCABLE_LASTS, SESSION_COOKIE, Session,
    Sessions, Started,
};
pub use sweep::{KEY_SWEPT_AFTER, SWEPT_AFTER};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// What a page of [`Sessions::sweep`] came to: the store's, as every sweep
/// of a store answers. A record of no kind this crate keeps is foreign.
pub use lunarlight_store::Swept;

/// The first part of the key of every record this crate keeps in the
/// store, unless the application names another.
pub const PREFIX: &str = "auth";

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// a refused sign-in into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

#[cfg(test)]
mod testing;

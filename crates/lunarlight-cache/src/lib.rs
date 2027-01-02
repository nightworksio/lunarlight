//! Layer 3, edges: a value kept for a time over any key-value store, worked
//! out once however many ask for it.
//!
//! A page that takes a second to work out, a rate another service is asked
//! for, a count over a large table: each is worked out for one reader and
//! good for the next. What goes wrong is what happens around it. A thousand
//! readers find it gone at the same moment and all work it out, a service
//! that is down for a minute takes every page with it, and one person's
//! page is shown to another. [`Cache`] settles those three.
//!
//! ```
//! use std::time::Duration;
//!
//! use lunarlight_cache::{Cache, Everyone, How, Kind, Lifetimes, Subject};
//! use lunarlight_testkit::{FakeKv, FakeRandom, StoppedClock, StoppedTimer};
//!
//! // What is kept is declared once: its name, whom it is for, its type and
//! // how long it is good for.
//! const RATES: Kind<Everyone, String> =
//!     Kind::new("rates", Lifetimes::new(Duration::from_mins(5)));
//! const PROFILE: Kind<Subject, String> =
//!     Kind::new("profile", Lifetimes::new(Duration::from_mins(1)));
//!
//! # let clock = StoppedClock::default();
//! # let timer = StoppedTimer::new(&clock);
//! # timer.ran(async {
//! let cache = Cache::new(
//!     FakeKv::default(),
//!     &clock,
//!     &timer,
//!     FakeRandom::seeded(1),
//!     vec!["cache".to_owned()],
//! );
//!
//! let euro = RATES.key("eur")?;
//! let first = cache.get(&euro, async || Ok::<_, ()>("1.08".to_owned())).await;
//! assert_eq!(first.unwrap().value, "1.08");
//!
//! // The second reader is served what the first worked out.
//! let second = cache.get(&euro, async || Err("it is not asked")).await.unwrap();
//! assert_eq!(second.value, "1.08");
//! assert!(matches!(second.how, How::Fresh));
//!
//! // A value for one person has no key without saying whom.
//! let ada = PROFILE.key(&Subject::new("user-1")?, "summary")?;
//! let ben = PROFILE.key(&Subject::new("user-2")?, "summary")?;
//! cache.get(&ada, async || Ok::<_, ()>("Ada".to_owned())).await.unwrap();
//! let served = cache.get(&ben, async || Ok::<_, ()>("Ben".to_owned())).await;
//! assert_eq!(served.unwrap().value, "Ben");
//! # Ok::<_, lunarlight_cache::KeyError>(())
//! # }).unwrap().unwrap();
//! ```
//!
//! # What is here, and what is not
//!
//! - [`Kind`], one kind of value that is kept: its name, its [`Lifetimes`],
//!   its type, and in that type whom it is for. A [`Key`] is made from it.
//! - [`Cache::get`], the value at a key, worked out where there is none.
//! - [`Cache::look`] and [`Cache::refresh`], the same in two steps, for a
//!   host that answers first and works after.
//! - [`Cache::forget`], for a value that is no longer right.
//! - [`Cache::sweep`], which removes what is past its time.
//! - No cache of HTTP responses: that is a protocol of its own, and what
//!   stands before a service speaks it. Only the meanings of the two stale
//!   lifetimes are taken from it.
//! - No memory of its own. A value is kept in the store alone, so a process
//!   never serves what another has already replaced, where the store's reads
//!   are never old. Over one that lags, a value replaced or forgotten may be
//!   served for as long as it does, so what says who may do what is not
//!   kept there.
//!
//! # Whom a value is for
//!
//! A kind is for [`Everyone`] or for one [`Subject`], as its type says. The
//! key of a kind for one is made with the subject, and there is no other way
//! to make one, so a value that is one person's is never kept where another
//! would find it by leaving the person out:
//!
//! ```compile_fail
//! use lunarlight_cache::{Kind, Lifetimes, Subject};
//!
//! const PROFILE: Kind<Subject, String> =
//!     Kind::new("profile", Lifetimes::new(std::time::Duration::from_mins(1)));
//! let _ = PROFILE.key("summary");
//! ```
//!
//! An empty subject is refused, since it is what a request nobody signed in
//! to is often read as. Whatever else decides what a value says, such as a
//! language or a role, belongs in the key's name.
//!
//! # Once, however many ask
//!
//! Within a process a lock for each key lets one reader work the value out
//! while the others wait. Across processes a lease in the store does: the
//! others look again, at growing pauses, until the value is there.
//!
//! A reader waits no longer than [`Limits::turn`], and then works the value
//! out itself, so a process that stopped half way holds nobody up for
//! longer. That is also when a value may be worked out twice: where it
//! takes longer than a turn.
//!
//! A failure is not kept. Where working a value out fails and there is no
//! stale one to serve, the next reader in line tries again.
//!
//! # Stale, by RFC 5861
//!
//! [`Lifetimes`] gives a value two more lifetimes, both counted from the end
//! of the first, with the meanings RFC 5861 gives them:
//!
//! - `stale-while-revalidate`: the stale value is served at once while one
//!   reader works it out again.
//! - `stale-if-error`: the value is worked out again first, and the stale
//!   one is served where that fails. [`How::InPlaceOf`] hands the failure
//!   over with it, so it is still reported.
//!
//! [`Cache::get`] names no runtime, so it starts nothing beside its caller:
//! of the readers that find a value stale, one waits for the new one and the
//! rest do not. A host that can work after it answered lets nobody wait:
//! [`Cache::look`] says a value is [`Look::Stale`], and [`Cache::refresh`]
//! goes where that host puts such work.
//!
//! # A cache never refuses
//!
//! Whatever is wrong with the store, the caller's own work is done and its
//! answer served:
//!
//! - an entry that cannot be read is a miss, and is written over;
//! - a store that fails is not waited for: the value is worked out, and
//!   [`Kept::Failed`] says why it was not kept;
//! - a value past [`Limits::bytes`] is served and not kept.
//!
//! The one failure [`Cache::get`] answers with is that of the caller's work.
//! A key alone is refused before anything is asked, with [`KeyError`]: one
//! longer than [`MOST_KEY_BYTES`], or for a subject that is empty.
//!
//! # Expiry, and what sweeps
//!
//! A key-value store of `lunarlight-store` has no expiry of its own, so an
//! entry says in its first line until when it is fresh and stale, and a
//! reader holds it to that. An entry past its time is never served, and it
//! is written over when its key is next asked for.
//!
//! **Nothing removes an entry nobody asks for again.** It stays in the store
//! until [`Cache::sweep`] is called, which goes through the entries a page
//! at a time and deletes those past their time, with the leases and the
//! marks that were left behind. An application whose keys come from its
//! readers calls it on a schedule, once a day or as its store fills up. One
//! with a handful of keys need not.
//!
//! The freshness of each entry is cut short by a random share of up to
//! [`Lifetimes::spread`] percent, so that keys made together, after a
//! release or by one page, do not run out together.
//!
//! # What a store shows
//!
//! An entry holds the value as its [`Record`](lunarlight_store::Record)
//! writes it, and its key names the subject. A store somebody else can read
//! is wrapped in `lunarlight-store`'s `Sealed`, which seals the values and
//! leaves the keys, so a subject is an id and never an address or a token.
//! No `Debug` here shows a key, a subject or a value.
//!
//! With the `problem` feature, which is off by default, [`KeyError`] explains
//! itself as a `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating.
#![deny(clippy::arithmetic_side_effects)]

mod cache;
mod entry;
mod key;
mod lifetimes;
mod limits;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
#[cfg(feature = "problem")]
mod problem;
mod served;

pub use cache::Cache;
pub use key::{Everyone, Key, KeyError, Kind, MOST_KEY_BYTES, Subject};
pub use lifetimes::Lifetimes;
pub use limits::Limits;
pub use served::{How, Kept, Look, Refreshed, Served};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
/// What a page of [`Cache::sweep`] came to: the store's, as every sweep of
/// a store answers, so a job that sweeps several reads each alike.
pub use lunarlight_store::Swept;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts
/// why there is no key to keep a value under into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];

//! A session begun again under a new id, and signed out of by the old one.
//!
//! A session is renewed while its person may sign out in another tab, whose
//! request carries the old id: the browser is handed the new one with the
//! answer that is still under way. So the old record is not removed. A
//! [`Mark`] takes its place, in one write that is made only over the session
//! that was read, and names the record that follows it.
//!
//! A sign-out that comes first takes the session away, and the write fails:
//! the new record is removed, and nobody was handed its id. One that comes
//! after it finds the mark, and ends what the mark names. There is no third
//! order. Everything else that reads a mark finds no session.
//!
//! The new record is written before the mark. Where the process stops between
//! the two, the old session stands, and the new one, whose id nobody has, is
//! swept once it was left unused for its idle time.

use std::time::Duration;

use lunarlight_clock::whole_seconds;
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_store::{Current, Kv};

use super::{Kept, Session, Sessions, Started};
use crate::kept::{self, CONTENDED, Record, TRIES};
use crate::refused::SignInRefusal;

/// How long after a session was renewed a request that carries its old id
/// ends the new one, by signing out or in: longer than the answer that hands
/// the browser the new id is under way. From then on a copy of the old
/// cookie does nothing at all.
pub(super) const FOLLOWED: Duration = Duration::from_mins(5);

/// How many renewals a sign-out follows. Each comes with a proof of who
/// somebody is, or a change of their rights, so no browser comes near it.
pub(super) const RENEWALS: usize = 32;

/// What stands where a session was that was begun again: the name of the
/// record it is kept as, which is the SHA-256 of its id and opens nothing,
/// and the second the mark is followed until.
struct Mark {
    next: String,
    expires: i64,
}

impl Mark {
    /// The mark that names the record at `key`, made at `now`.
    fn to(key: &[String], now: i64) -> Self {
        Self {
            next: key.last().cloned().unwrap_or_default(),
            expires: now.saturating_add(whole_seconds(FOLLOWED)),
        }
    }

    /// The mark `value` is, where it is one.
    fn read(value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        Some(Self {
            next: record.text("next")?.to_owned(),
            expires: record.number("expires")?,
        })
    }

    /// It, as the store keeps it: with the second it ends at under the name
    /// every record that ends has it, which the sweep reads.
    fn written(&self) -> String {
        let expires = self.expires.to_string();
        New::Object(vec![
            ("next", New::String(&self.next)),
            ("expires", New::Number(&expires)),
        ])
        .compact()
    }
}

/// Whether `value` marks a session that was begun again.
pub(super) fn is_mark(value: &[u8]) -> bool {
    Mark::read(value).is_some()
}

impl Sessions {
    /// `session` begun again at `now` under a new id and under `epoch`, and
    /// the old id ended.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where the session is kept no more, or
    /// another request began it again; [`SignInRefusal::Unrandom`] where no
    /// id could be drawn; and [`SignInRefusal::Store`] where the store did
    /// not answer, or other requests wrote the session each time it was
    /// read.
    pub(super) async fn renewed<K, R>(
        &self,
        kv: &K,
        random: &R,
        session: &Session,
        epoch: i64,
        now: i64,
    ) -> Result<Started, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
    {
        let key = session.kept_at()?;
        let times = (session.created, now);
        let begun = self.begun(kv, random, &session.subject, epoch, times);
        let started = begun.await?;
        let mark = Mark::to(&started.session.key, now).written();
        let marked = marked(kv, key, &mark).await;
        if marked == Ok(true) {
            return Ok(started);
        }
        // Nobody was handed its id, so one that could not be removed opens
        // nothing either, and is left to the sweep.
        kept::remove(kv, &started.session.key).await?;
        marked.and(Err(SignInRefusal::NoSession))
    }

    /// The session kept at `key` ended, and where it was begun again the one
    /// that followed it, however often it was. With `at`, the second a
    /// request came that carries an id nobody looked up yet, a mark is
    /// followed until it expires.
    ///
    /// A mark is left where it is: where the store does not answer for the
    /// session it leads to, whoever asks again is led there again.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer, or the
    /// session stands still: other requests wrote it each time it was read,
    /// or it was begun again more than [`RENEWALS`] times.
    pub(super) async fn ended_from<K>(
        &self,
        kv: &K,
        mut key: Vec<String>,
        at: Option<i64>,
    ) -> Result<(), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        for _ in 0..=RENEWALS {
            let Some(mark) = removed_or_marked(kv, &key).await? else {
                return Ok(());
            };
            if at.is_some_and(|at| at >= mark.expires) {
                return Ok(());
            }
            key = self.place.named(&mark.next);
        }
        Err(CONTENDED)
    }
}

/// Whether `mark` was written over the session at `key`: not where there is
/// none, or another mark is there already.
///
/// A store that did not answer the write may have kept it, so it is asked
/// what is there: with the mark in place the old id is ended, and taking the
/// new session away would sign its person out.
async fn marked<K: Kv + ?Sized>(kv: &K, key: &[String], mark: &str) -> Result<bool, SignInRefusal> {
    for _ in 0..TRIES {
        let Some(stamped) = kept::read(kv, key).await? else {
            return Ok(false);
        };
        if Kept::read(&stamped.value).is_none() {
            return Ok(false);
        }
        match kept::written(kv, key, mark, Some(stamped.versionstamp)).await {
            Ok(true) => return Ok(true),
            Ok(false) => {}
            Err(refused) => {
                let there = kept::read(kv, key).await.ok().flatten();
                let ours = there.is_some_and(|there| there.value == mark.as_bytes());
                return if ours { Ok(true) } else { Err(refused) };
            }
        }
    }
    Err(CONTENDED)
}

/// The mark at `key`; none where there is nothing, or what was there is no
/// mark and is removed.
async fn removed_or_marked<K: Kv + ?Sized>(
    kv: &K,
    key: &[String],
) -> Result<Option<Mark>, SignInRefusal> {
    for _ in 0..TRIES {
        let Some(stamped) = kept::read(kv, key).await? else {
            return Ok(None);
        };
        if let Some(mark) = Mark::read(&stamped.value) {
            return Ok(Some(mark));
        }
        if kept::removed_as(kv, key, stamped.versionstamp).await? {
            return Ok(None);
        }
    }
    Err(CONTENDED)
}

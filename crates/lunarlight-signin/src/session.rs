//! Sessions in a cookie: an opaque id in the browser, and the session kept
//! in the store.
//!
//! The cookie holds 256 random bits and nothing else, so there is nothing
//! in it to read or to forge, and a session is ended by removing it from
//! the store, which a signed cookie cannot be. The store keeps it under
//! the id's SHA-256, so a copy of the store names no session a browser
//! could present.
//!
//! A session is begun anew on every sign-in, with an id drawn then, and
//! the session the browser carried before is ended: an id somebody planted
//! in the browser before the person signed in, or one copied from it, is
//! not the one they are signed in under. Nothing presented is ever taken
//! as an id: one the store does not hold is refused, never begun.
//!
//! Every session of one subject is ended at once by moving the subject's
//! epoch on: a number the store keeps for each subject, which a session
//! is begun under and has to equal when it is found. So ending them all
//! is one write, whichever browsers hold them, and a session begun as
//! they were ended is ended too: it was begun under the number read
//! before the write, and before its subject was judged. What it costs is a
//! read of the epoch beside the read of the session, on each request that
//! carries one.
//!
//! A list of each subject's sessions would cost that read nothing and a
//! write on every sign-in, and could not end a session that was being
//! begun while the list was read.
//!
//! A subject who has a second factor is signed in by [`SecondFactor`]
//! alone, which begins their session once a code held. Every other sign-in
//! reads whether they have one, one read more, and is refused where they
//! do.
//!
//! [`SecondFactor`]: crate::SecondFactor

use std::fmt;
use std::time::Duration;

use http::{HeaderMap, Response};
use lunarlight_clock::{Clock, whole_second, whole_seconds};
use lunarlight_http::SetCookie;
use lunarlight_json::New;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_session::{FormToken, Limits, SessionId, SessionKey, Standing};
use lunarlight_store::{Current, FailedKind, Kv, Stamped, Versionstamp};

use crate::bearer::Bearer;
use crate::cookie::{self, Jar, Presented};
use crate::kept::{self, Place, Record};
use crate::kind;
use crate::proven::{Proven, Proving};
use crate::refused::{SignInRefusal, stored};

mod renewed;

/// The session cookie's name unless the application names another: with
/// the `__Host-` prefix, which a browser takes only from this host, over
/// TLS, for the path `/`, so that no other host of the same site can set
/// it in the browser in its place.
pub const SESSION_COOKIE: &str = "__Host-session";

pub use lunarlight_session::{ABSOLUTE, IDLE};

/// How long ago, at most, a person signed in who changes what their account
/// is proven by, unless the application says.
pub const FRESH: Duration = Duration::from_mins(10);

/// What setting a refusal of a session's names.
const WHAT: &str = "session's cookie";

/// What setting the refusal of a subject's epoch that cannot be read, or
/// moved on no further, names.
const EPOCH: &str = "epoch of a subject's sessions";

/// What setting the refusal of a sign-in that asks an account for no second
/// factor, though it has one, names.
const UNASKED: &str = "sign-in, which asks for no second factor";

/// What setting the refusal of a subject that is none names.
const SUBJECT: &str = "session's subject";

/// How many times a subject's epoch is read again to move it on, where
/// another request moved it between the read and the write: two people
/// ending one account's sessions in the same moment.
const TURNS: usize = 8;

/// How sessions are kept: the cookie that names one, how long one lasts
/// unused and at all, as `session`'s [`Limits`] judge it, and where in the
/// store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sessions {
    jar: Jar,
    limits: Limits,
    place: Place,
    epochs: Place,
    /// Where [`SecondFactor`](crate::SecondFactor) keeps an account's.
    factors: Place,
}

impl Default for Sessions {
    fn default() -> Self {
        Self::new()
    }
}

impl Sessions {
    /// Sessions in the cookie [`SESSION_COOKIE`], `Secure`, `HttpOnly` and
    /// `SameSite=Lax`, kept [`IDLE`] unused and [`ABSOLUTE`] at most, below
    /// [`PREFIX`](crate::PREFIX) in the store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            jar: Jar::fixed(SESSION_COOKIE),
            limits: Limits::new(),
            place: Place::new(crate::PREFIX, kind::SESSION),
            epochs: Place::new(crate::PREFIX, kind::EPOCH),
            factors: Place::new(crate::PREFIX, kind::FACTOR),
        }
    }

    /// Sessions in the cookie `name`. A name without the `__Host-` prefix
    /// lets another host of the site set the cookie, so it is for an
    /// application that cannot be served from a host of its own.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `name` is not a token.
    pub fn cookie(self, name: &str) -> Result<Self, SignInRefusal> {
        Ok(Self {
            jar: Jar::named(name, WHAT)?,
            ..self
        })
    }

    /// Sessions whose cookie is `SameSite=Strict`: not sent on a link
    /// followed from another site, so a person who follows one arrives
    /// signed out. For an application that every page of which changes
    /// something.
    #[must_use]
    pub fn strict(self) -> Self {
        Self {
            jar: self.jar.strict(),
            ..self
        }
    }

    /// Sessions kept `idle` unused: a session not used for that long is
    /// ended when it is next presented.
    #[must_use]
    pub const fn idle(mut self, idle: Duration) -> Self {
        self.limits = self.limits.idle(idle);
        self
    }

    /// Sessions kept `absolute` at most from their sign-in, however much
    /// they are used, and the cookie kept by the browser as long.
    #[must_use]
    pub const fn absolute(mut self, absolute: Duration) -> Self {
        self.limits = self.limits.absolute(absolute);
        self
    }

    /// Sessions kept below `prefix` in the store, beside what else the
    /// application keeps there, and the second factors of their subjects.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            place: self.place.below(prefix),
            epochs: self.epochs.below(prefix),
            factors: self.factors.below(prefix),
            ..self
        }
    }

    /// The cookie's name.
    #[must_use]
    pub fn cookie_name(&self) -> &str {
        self.jar.name()
    }

    /// `subject`, who is about to prove who they are, with the number their
    /// sessions are begun under: read before anything of them is judged, so
    /// that a session begun for them once it held is ended by whatever ended
    /// their sessions meanwhile, as a password reset does.
    ///
    /// The subject is the application's own id of whoever signs in, such as
    /// an account's number, and no secret.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `subject` is empty, or what is kept of
    /// their sessions cannot be read; and [`SignInRefusal::Store`] where the
    /// store did not answer.
    pub async fn proving<K>(&self, kv: &K, subject: &str) -> Result<Proving, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        if subject.is_empty() {
            return Err(SignInRefusal::Setting { what: SUBJECT });
        }
        let (epoch, _) = self.epoch(kv, subject).await?;
        Ok(Proving::new(subject, epoch.number, epoch.ended))
    }

    /// A session begun for `proven`, who just signed in: its id and its
    /// form's token drawn from `random`, kept in `kv`, and the cookie that
    /// carries its id. The session the request's `headers` carried before,
    /// where the store holds one, is ended, whoever it was of.
    ///
    /// Where their sessions were all ended since they began to prove who they
    /// are, this one is ended with them: its cookie opens nothing.
    ///
    /// A subject that has a second factor is refused, and no session begun:
    /// they are signed in by [`SecondFactor`](crate::SecondFactor) alone. So
    /// a route that forgets to ask for a code, whatever a person proved
    /// there, a link, a password or a provider's word, lets nobody past it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where the subject has a second factor,
    /// [`SignInRefusal::Unrandom`] where no id could be drawn, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub async fn start<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        headers: &HeaderMap,
        proven: &Proven,
    ) -> Result<Started, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        if self.factor(kv, proven.subject()).await?.is_some() {
            return Err(SignInRefusal::Setting { what: UNASKED });
        }
        self.start_proven(kv, random, clock, headers, proven).await
    }

    /// The record of `subject`'s second factor, where they have one.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub(crate) async fn factor<K>(
        &self,
        kv: &K,
        subject: &str,
    ) -> Result<Option<Stamped>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        kept::read(kv, &self.factor_key(subject)).await
    }

    /// The key of the record of `subject`'s second factor.
    pub(crate) fn factor_key(&self, subject: &str) -> Vec<String> {
        self.factors.of_token(subject)
    }

    /// A session begun as [`start`](Self::start) begins one, for a subject
    /// who proved every factor they have, or has one alone.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Unrandom`] where no id could be drawn, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub(crate) async fn start_proven<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        headers: &HeaderMap,
        proven: &Proven,
    ) -> Result<Started, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let now = whole_second(clock.now());
        if let Presented::One(before) = self.jar.presented(headers) {
            // Where it cannot be ended nobody is signed in: a copy of its
            // cookie would be of use still.
            let key = self.place.of_session(&SessionKey::of(before.expose()));
            self.ended_from(kv, key, Some(now)).await?;
        }
        // Under the number read before they were judged: where the subject's
        // sessions are ended before this one is written, this one was begun
        // under the number they were ended at, and is ended with them.
        self.begun(kv, random, proven.subject(), proven.epoch(), (now, now))
            .await
    }

    /// The number a session of `subject` is begun under, which moves on as
    /// their sessions are all ended: for what is kept in the store and is to
    /// end with them, which keeps the number and stands while it is this one.
    /// A second would not do, as of two things in one second none says which
    /// came first.
    ///
    /// # Errors
    ///
    /// As [`ended`](Self::ended) says.
    pub(crate) async fn under<K>(&self, kv: &K, subject: &str) -> Result<i64, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        Ok(self.epoch(kv, subject).await?.0.number)
    }

    /// The session the request's `headers` carry, where they carry its
    /// cookie: none where they carry none, as a request to a page anyone
    /// may see does.
    ///
    /// A session whose time is up, unused for longer than its idle time
    /// or older than its absolute lifetime, is ended as it is found. One
    /// begun before its subject's sessions were all ended is refused. One
    /// that is used is written as used now, at most once a minute.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where the cookie is there twice, names
    /// no session the store holds, or names one of a subject whose
    /// sessions were ended since it was begun;
    /// [`SignInRefusal::SessionIdle`] and [`SignInRefusal::SessionExpired`]
    /// where its time is up; [`SignInRefusal::Store`] where the store did
    /// not answer; and [`SignInRefusal::Setting`] where the subject's epoch
    /// is kept as nothing that is one.
    pub async fn load<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<Option<Session>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        let id = match self.jar.presented(headers) {
            Presented::Absent => return Ok(None),
            Presented::Many => return Err(SignInRefusal::NoSession),
            Presented::One(id) => id,
        };
        let key = self.place.of_session(&SessionKey::of(id.expose()));
        let stamped = kept::read(kv, &key)
            .await?
            .ok_or(SignInRefusal::NoSession)?;
        let Some(found) = Kept::read(&stamped.value) else {
            // What marks a session begun again stays, for a sign-out that
            // carries the old id still.
            if !renewed::is_mark(&stamped.value) {
                kept::removed_as(kv, &key, stamped.versionstamp).await?;
            }
            return Err(SignInRefusal::NoSession);
        };
        let (epoch, _) = self.epoch(kv, &found.subject).await?;
        if epoch.number != found.epoch {
            // Its record is left to the sweep: one that is gone says that
            // somebody signed out, which `end_others` asks of the record
            // once it has moved the number on.
            return Err(SignInRefusal::NoSession);
        }
        let now = whole_second(clock.now());
        let standing = self.limits.standing(found.created, found.seen, now);
        if !standing.holds() {
            // As it was read alone: what another request put there since is
            // a session used just now, or the mark of one begun again.
            kept::removed_as(kv, &key, stamped.versionstamp).await?;
            return Err(if standing == Standing::Expired {
                SignInRefusal::SessionExpired
            } else {
                SignInRefusal::SessionIdle
            });
        }
        let mut session = found.into_session(key);
        if standing == Standing::Touch {
            let touched = Kept::of(&session, now).written();
            // A write lost to a request that wrote the session first loses
            // nothing: that one wrote it as used as late.
            let written = kv
                .set_if(
                    &session.key,
                    touched.into_bytes(),
                    Some(stamped.versionstamp),
                )
                .await
                .map_err(|error| stored(&error))?;
            if written.is_some() {
                session.seen = now;
            }
        }
        Ok(Some(session))
    }

    /// That `session`, as a request was found to carry it, stands still: it
    /// is kept, and its subject's sessions were not all ended since.
    ///
    /// A request reads its session as it arrives and works on for as long as
    /// it takes, while its person may sign out or reset their password. So it
    /// is asked again just before something is kept that outlives the
    /// session, as a second factor and a passkey do.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where it does not, one begun again under
    /// another id among them; and as [`ended`](Self::ended) says.
    pub async fn stands<K>(&self, kv: &K, session: &Session) -> Result<(), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        if self.keeps(kv, session).await?
            && self.under(kv, &session.subject).await? == session.epoch
        {
            Ok(())
        } else {
            Err(SignInRefusal::NoSession)
        }
    }

    /// Whether the store keeps `session` as one, under the id it was found by.
    async fn keeps<K>(&self, kv: &K, session: &Session) -> Result<bool, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        let kept = kept::read(kv, &session.key).await?;
        Ok(kept.is_some_and(|stamped| Kept::read(&stamped.value).is_some()))
    }

    /// `session`, begun again under a new id, its form's token drawn anew,
    /// and the old id ended: for a session whose holder was just asked to
    /// prove themselves again, or whose rights changed, so that a copy of
    /// the cookie taken before is of no use. It keeps its subject and its
    /// sign-in's time, so its absolute lifetime is counted as it was.
    ///
    /// One that was ended since it was found is not begun again: whoever
    /// signed out stays so, whatever another request of the session does. A
    /// sign-out that comes with the old id, before the browser was handed the
    /// new one, ends the new one.
    ///
    /// Whoever is refused is handed no new id, and the session stands as it
    /// did, or was ended by another request.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where it is kept no more, begun again by
    /// another request among them,
    /// [`SignInRefusal::Unrandom`] where no id could be drawn, and
    /// [`SignInRefusal::Store`] where the store did not answer.
    pub async fn rotate<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        session: &Session,
    ) -> Result<Started, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        // Under the number it was found under: one whose subject's sessions
        // were ended since is begun again as ended as it was.
        let now = whole_second(clock.now());
        self.renewed(kv, random, session, session.epoch, now).await
    }

    /// Every session of `subject` ended, whichever browsers hold them and
    /// however many there are: for an account whose password was reset,
    /// or that was closed. A session begun while this runs is ended with
    /// them, and one begun after it has answered is not.
    ///
    /// The sessions' records stay in the store until their own time is up
    /// and they are [swept](Self::sweep); none of them admits a request.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `subject` is empty, or its epoch is
    /// kept as nothing that is one; and [`SignInRefusal::Store`] where the
    /// store did not answer, or the epoch was moved by other requests
    /// each of the times it was read.
    pub async fn end_all<K, C>(&self, kv: &K, clock: &C, subject: &str) -> Result<(), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        self.moved(kv, clock, subject, None).await?;
        Ok(())
    }

    /// Every session of `session`'s subject ended but this one, which is
    /// begun again under a new id as [`rotate`](Self::rotate) begins it:
    /// for whoever just changed their password, who stays signed in in
    /// the browser they changed it in and nowhere else.
    ///
    /// The others are ended only where `session` still stands. One that was
    /// ended since it was found, alone or with its subject's others, is
    /// refused, and ends nothing: it is no session to keep. One signed out of
    /// while the others are ended is not begun again either, and the others
    /// are ended by then.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where `session` was ended since it was
    /// found; as [`end_all`](Self::end_all) says; and
    /// [`SignInRefusal::Unrandom`] where no id could be drawn.
    ///
    /// Whoever is refused is signed in still or not at all, and never under
    /// a new id: their next request says which. Where they are signed in,
    /// the others may stand, and it is asked again. Where the new session
    /// could not be begun, every session of the subject is ended, this one
    /// too.
    pub async fn end_others<K, R, C>(
        &self,
        kv: &K,
        random: &R,
        clock: &C,
        session: &Session,
    ) -> Result<Started, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        // Asked first, so that one that was signed out of ends nothing.
        if !self.keeps(kv, session).await? {
            return Err(SignInRefusal::NoSession);
        }
        let held = Some(session.epoch);
        let epoch = self.moved(kv, clock, &session.subject, held).await?;
        // Begun again after the number has moved, so that a store that does
        // not move it leaves the session as it was. The record is there still
        // unless somebody signed out, or in again, as no request removes one
        // for the number it was begun under.
        let now = whole_second(clock.now());
        self.renewed(kv, random, session, epoch, now).await
    }

    /// The second every session of `subject` was last ended at, by
    /// [`end_all`](Self::end_all) or [`end_others`](Self::end_others), in
    /// seconds since 1970; none where they never were.
    ///
    /// It is for a credential of the subject's that is no session, which
    /// the application holds to it: one issued in that second or before
    /// it is of before the password was reset, as
    /// [`still`](Self::still) judges a bearer token.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer, and
    /// [`SignInRefusal::Setting`] where the epoch is kept as nothing that
    /// is one.
    pub async fn ended<K>(&self, kv: &K, subject: &str) -> Result<Option<i64>, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        Ok(self.epoch(kv, subject).await?.0.ended)
    }

    /// Whether `bearer` is a token of after its subject's sessions were
    /// last all ended: issued in a later second than they were. A token
    /// that names no subject is one, as nobody's sessions end it.
    ///
    /// What a token says is checked without the store, so one issued
    /// before a password was reset reads as good until it expires. This
    /// is what ends it, asked of every request that carries one.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::BearerEnded`] where it is not, and as
    /// [`ended`](Self::ended) says.
    pub async fn still<K>(&self, kv: &K, bearer: &Bearer) -> Result<(), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        let Some(subject) = bearer.subject() else {
            return Ok(());
        };
        let issued = whole_second(bearer.claims().issued());
        match self.ended(kv, subject).await? {
            Some(ended) if issued <= ended => Err(SignInRefusal::BearerEnded),
            _ => Ok(()),
        }
    }

    /// `session` ended: no longer kept, and the cookie that takes its id
    /// away from the browser. Where another request began it again since it
    /// was found, the one it was begun as is ended.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Store`] where the store did not answer, or other
    /// requests wrote the session each time it was read: it stands then, and
    /// nobody is told that they are signed out.
    pub async fn end<K: Kv + Current + ?Sized>(
        &self,
        kv: &K,
        session: &Session,
    ) -> Result<SetCookie, SignInRefusal> {
        self.ended_from(kv, session.key.clone(), None).await?;
        self.cleared()
    }

    /// The session the request's `headers` carry ended, as [`end`](Self::end)
    /// ends one, and the cookie that takes its id away from the browser: for
    /// the route that signs a person out.
    ///
    /// It asks for no [`Session`], which [`load`](Self::load) finds under the
    /// old id no more once another tab's request began the session again. A
    /// route that takes one refuses such a sign-out, and the browser is then
    /// handed the new id with that request's answer. This one ends the session
    /// it was begun as.
    ///
    /// A request that carries no session's cookie, or one that names nothing
    /// that is kept, is signed out as it is.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NoSession`] where the cookie is there twice, as which
    /// is the session's is not the request's to say; and
    /// [`SignInRefusal::Store`] as [`end`](Self::end) says.
    pub async fn sign_out<K, C>(
        &self,
        kv: &K,
        clock: &C,
        headers: &HeaderMap,
    ) -> Result<SetCookie, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        match self.jar.presented(headers) {
            Presented::Absent => {}
            Presented::Many => return Err(SignInRefusal::NoSession),
            Presented::One(id) => {
                let key = self.place.of_session(&SessionKey::of(id.expose()));
                let now = whole_second(clock.now());
                self.ended_from(kv, key, Some(now)).await?;
            }
        }
        self.cleared()
    }

    /// The cookie that takes a session's id away from the browser: for the
    /// answer to a request whose session is no longer kept.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which an empty value never is.
    pub fn cleared(&self) -> Result<SetCookie, SignInRefusal> {
        self.jar.cleared(WHAT)
    }

    /// The prefix they are kept below.
    pub(crate) fn below(&self) -> &str {
        self.place.prefix()
    }

    /// Whether `value` keeps a session whose time was up by the second `at`.
    /// What marks one begun again is none, and ends as a link does.
    pub(crate) fn over(&self, value: &[u8], at: i64) -> bool {
        Kept::read(value)
            .is_some_and(|kept| !self.limits.standing(kept.created, kept.seen, at).holds())
    }

    /// The epoch of `subject`'s sessions as the store keeps it, with the
    /// versionstamp it is moved on from: the first, with none, where the
    /// store keeps none.
    async fn epoch<K>(
        &self,
        kv: &K,
        subject: &str,
    ) -> Result<(Epoch, Option<Versionstamp>), SignInRefusal>
    where
        K: Kv + Current + ?Sized,
    {
        let key = self.epochs.of_token(subject);
        let Some(stamped) = kept::read(kv, &key).await? else {
            return Ok((Epoch::default(), None));
        };
        // One that cannot be read admits nobody: read as the first, it
        // would admit every session the subject's last ending ended.
        let epoch = Epoch::read(&stamped.value).ok_or(SignInRefusal::Setting { what: EPOCH })?;
        Ok((epoch, Some(stamped.versionstamp)))
    }

    /// The epoch of `subject`'s sessions moved on by one, at the time
    /// `clock` reads, and the number it is moved to: only from `held`,
    /// where one is given.
    ///
    /// It is written where no other request wrote it since it was read,
    /// and read again where one did, so of two that end one subject's
    /// sessions at once each moves it on by one.
    async fn moved<K, C>(
        &self,
        kv: &K,
        clock: &C,
        subject: &str,
        held: Option<i64>,
    ) -> Result<i64, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        C: Clock + ?Sized,
    {
        if subject.is_empty() {
            return Err(SignInRefusal::Setting { what: SUBJECT });
        }
        let key = self.epochs.of_token(subject);
        let now = whole_second(clock.now());
        for _ in 0..TURNS {
            let (epoch, stamp) = self.epoch(kv, subject).await?;
            if held.is_some_and(|held| held != epoch.number) {
                return Err(SignInRefusal::NoSession);
            }
            let number = epoch.number.checked_add(1);
            let number = number.ok_or(SignInRefusal::Setting { what: EPOCH })?;
            // Never earlier than it was ended before, whatever the clock
            // reads: a credential that was ended stays ended.
            let ended = epoch.ended.map_or(now, |before| before.max(now));
            let moved = Epoch {
                number,
                ended: Some(ended),
            };
            let written = kv
                .set_if(&key, moved.written().into_bytes(), stamp)
                .await
                .map_err(|error| stored(&error))?;
            if written.is_some() {
                return Ok(number);
            }
        }
        Err(SignInRefusal::Store {
            failed: FailedKind::Unavailable,
        })
    }

    /// A session of `subject`, begun under its epoch `epoch`, signed in
    /// to at `created` and used last at `now`, under an id drawn from
    /// `random`, and the cookie that carries it for as long as it is
    /// kept.
    async fn begun<K, R>(
        &self,
        kv: &K,
        random: &R,
        subject: &str,
        epoch: i64,
        (created, now): (i64, i64),
    ) -> Result<Started, SignInRefusal>
    where
        K: Kv + Current + ?Sized,
        R: Random + ?Sized,
    {
        let id = SessionId::draw(random).map_err(|_| SignInRefusal::Unrandom)?;
        let csrf = FormToken::draw(random).map_err(|_| SignInRefusal::Unrandom)?;
        let session = Session {
            key: self.place.of_session(&id.key()),
            subject: subject.to_owned(),
            csrf,
            epoch,
            created,
            seen: now,
        };
        kept::put(kv, &session.key, Kept::of(&session, now).written()).await?;
        let value = Secret::new(id.expose().to_owned());
        let lasting = self.limits.left(created, now);
        let cookie = self.jar.issued(value, lasting, WHAT)?;
        Ok(Started { session, cookie })
    }
}

/// A session a request carries, as the store keeps it: whose it is, its
/// form's token, and when it was begun and last used.
///
/// Its `Debug` shows its subject and its times, which are the
/// application's ids and no secret, and neither its key nor its token.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    key: Vec<String>,
    subject: String,
    csrf: FormToken,
    epoch: i64,
    created: i64,
    seen: i64,
}

impl Session {
    /// Whose it is: the application's id of whoever signed in.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// The token its forms carry, which a request that says nothing of
    /// where it was sent from has to carry back: written into a form's
    /// hidden field, or a header a page's script sends.
    #[must_use]
    pub const fn csrf(&self) -> &FormToken {
        &self.csrf
    }

    /// The number of its subject's sessions it was begun under, as
    /// [`Sessions::under`] reads it: what an access key made in it keeps, to
    /// end with it.
    #[cfg(feature = "access-key")]
    pub(crate) const fn under(&self) -> i64 {
        self.epoch
    }

    /// When it was begun, at sign-in, in seconds since 1970.
    #[must_use]
    pub const fn created(&self) -> i64 {
        self.created
    }

    /// That its holder signed in less than `within` ago, by the time `clock`
    /// reads: for a change to what their account is proven by, or to where
    /// they are reached, which a session somebody else took is not to make
    /// (OWASP's ASVS 5.0, 7.5.1).
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::NotFresh`] where they did not.
    pub fn signed_in_within<C>(&self, clock: &C, within: Duration) -> Result<(), SignInRefusal>
    where
        C: Clock + ?Sized,
    {
        let since = whole_second(clock.now()).saturating_sub(self.created);
        if since < whole_seconds(within) {
            Ok(())
        } else {
            Err(SignInRefusal::NotFresh)
        }
    }

    /// When it was last written as used, in seconds since 1970.
    #[must_use]
    pub const fn seen(&self) -> i64 {
        self.seen
    }
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("subject", &self.subject)
            .field("created", &self.created)
            .field("seen", &self.seen)
            .finish_non_exhaustive()
    }
}

/// A session just begun: the session, and the cookie the answer sets.
///
/// Its `Debug` shows the session as it shows itself, and the cookie
/// redacted.
#[derive(Clone)]
pub struct Started {
    session: Session,
    cookie: SetCookie,
}

impl Started {
    /// The session.
    #[must_use]
    pub const fn session(&self) -> &Session {
        &self.session
    }

    /// The cookie that carries its id, which the answer to the sign-in
    /// sets.
    #[must_use]
    pub const fn cookie(&self) -> &SetCookie {
        &self.cookie
    }

    /// `response`, setting the cookie.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`], which no cookie this crate makes is.
    pub fn set<B>(&self, response: &mut Response<B>) -> Result<(), SignInRefusal> {
        cookie::set(response, &self.cookie, WHAT)
    }
}

impl fmt::Debug for Started {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Started")
            .field("session", &self.session)
            .field("cookie", &self.cookie)
            .finish_non_exhaustive()
    }
}

/// The epoch of one subject's sessions, as the store keeps it: the number
/// a session of the subject's is begun under and found under, and the
/// second they were last all ended at, where they ever were.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Epoch {
    number: i64,
    ended: Option<i64>,
}

impl Epoch {
    /// The epoch `value` keeps, where it keeps one.
    fn read(value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        Some(Self {
            number: record.number("epoch")?,
            ended: Some(record.number("ended")?),
        })
    }

    /// It, as the store keeps it once the sessions were ended.
    fn written(self) -> String {
        let number = self.number.to_string();
        let ended = self.ended.unwrap_or_default().to_string();
        New::Object(vec![
            ("epoch", New::Number(&number)),
            ("ended", New::Number(&ended)),
        ])
        .compact()
    }
}

/// A session as the store keeps it.
struct Kept {
    subject: String,
    csrf: FormToken,
    epoch: i64,
    created: i64,
    seen: i64,
}

impl Kept {
    /// `session`, as used last at `seen`.
    fn of(session: &Session, seen: i64) -> Self {
        Self {
            subject: session.subject.clone(),
            csrf: session.csrf.clone(),
            epoch: session.epoch,
            created: session.created,
            seen,
        }
    }

    /// The session `value` keeps, where it keeps one.
    fn read(value: &[u8]) -> Option<Self> {
        let record = Record::read(std::str::from_utf8(value).ok()?)?;
        Some(Self {
            subject: record.text("subject")?.to_owned(),
            csrf: FormToken::kept(record.text("csrf")?.to_owned()),
            epoch: record.number("epoch")?,
            created: record.number("created")?,
            seen: record.number("seen")?,
        })
    }

    /// It, as the store keeps it.
    fn written(&self) -> String {
        let (created, seen) = (self.created.to_string(), self.seen.to_string());
        let epoch = self.epoch.to_string();
        New::Object(vec![
            ("subject", New::String(&self.subject)),
            ("csrf", New::String(self.csrf.expose())),
            ("epoch", New::Number(&epoch)),
            ("created", New::Number(&created)),
            ("seen", New::Number(&seen)),
        ])
        .compact()
    }

    /// The session it keeps at `key`.
    fn into_session(self, key: Vec<String>) -> Session {
        Session {
            key,
            subject: self.subject,
            csrf: self.csrf,
            epoch: self.epoch,
            created: self.created,
            seen: self.seen,
        }
    }
}

#[cfg(test)]
mod tests;

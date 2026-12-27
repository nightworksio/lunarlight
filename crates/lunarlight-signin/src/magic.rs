//! Sign-in by a link sent to an address, with no password.
//!
//! A person asks by their address, the application mails them a link, and
//! following it begins their session. The link carries a token of
//! `lunarlight-token`'s, signed under a key the application holds and
//! made for this purpose alone, so a forged or a stale one is refused
//! with nothing looked up, and a bearer token opens nothing here. It
//! lasts minutes, and what is kept of it is removed as it is followed, in
//! one step that only the first of any number of requests makes. It opens
//! for as long as its address signs its subject in.
//!
//! # What an answer says
//!
//! Asking answers the same whether the address signs anybody in or not.
//! The same work is done for both: the address is counted against its
//! limits, the application is asked whose it is, a token is signed and
//! its hash kept, and the mail is written. For an address nobody signs in by, the token and
//! the mail are then let go and nothing is sent.
//!
//! Nothing is sent before the answer: the mail is put in an [`Outbox`],
//! which sends it once the application has answered. What is not made equal
//! is the application's own: how long its [`Addresses`] takes to find
//! somebody or nobody.
//!
//! # What binds a link
//!
//! Nothing binds a link to the browser that asked for it: a mail is read
//! on another device as often as not, and the link opens there. What a
//! link proves is that whoever follows it reads the mail of its address,
//! within its minutes, once.
//!
//! So the request that opens a link is one another site can send. Nobody
//! else's account is opened by that, since nobody else holds the token.
//! What it allows is a sign-in the person did not ask for: somebody asks
//! for a link to their own address and has another person's browser
//! follow it, and that person then works in an account that is not
//! theirs. No cookie and no CSRF check of this crate holds it off, as the
//! request is a `GET` that carries neither.
//!
//! An application holds it off by what its callback does:
//!
//! - Its `GET` signs nobody in. It reads the link with
//!   [`MagicLinks::check`], which spends nothing, and shows a page that
//!   names the account and asks. The page's form posts the token back,
//!   and that request, held to the application's own pages by
//!   [`Csrf::check`](crate::Csrf::check), is the one that calls
//!   [`MagicLinks::open`]. A mail scanner or a browser that fetches the
//!   link ahead of its reader then spends no link either.
//! - A browser that carries a session of another subject is asked before
//!   that session is ended, as every sign-in ends the one the browser
//!   carried.
//! - Its page is answered with `Referrer-Policy: same-origin`, which tells
//!   no other site its address and leaves its form an `Origin`, and the
//!   answer to the post sends the browser on to an address with no token
//!   in it.

use std::fmt;
use std::time::Duration;

use http::{HeaderMap, Uri};
use lunarlight_clock::{Clock, whole_second};
use lunarlight_crypto::{Signer, Verifier};
use lunarlight_json::New;
use lunarlight_locale::Tag;
use lunarlight_rand::Random;
use lunarlight_secret::Secret;
use lunarlight_store::{Current, Kv, Limit, Rate, Stamped};
use lunarlight_token::{Claims, Expect, Keys, Kind, Mint, Signing};

use crate::account::{named, unkept};
use crate::kept::{self, Place, Record};
use crate::kind;
use crate::limited;
use crate::link::Link;
use crate::notice::Notice;
use crate::outbox::Outbox;
use crate::proven::{Proven, Proving};
use crate::refused::{SignInRefusal, stored};
use crate::session::{Sessions, Started};

mod mail;
mod who;

use mail::Mails;
pub use mail::{LINK_MARK, Letter, LinkMail};
pub use who::{Addresses, DynAddresses};

/// The purpose a sign-in link's token is made for, which no other token
/// of the application's shares.
pub const MAGIC_PURPOSE: &str = "magic-link";

/// The parameter of the callback's address that carries the token.
pub const MAGIC_PARAMETER: &str = "token";

/// How long a sign-in link lasts unless the application says: long enough
/// to find the mail, and short enough that a mailbox read later opens
/// nothing.
pub const MAGIC_LASTS: Duration = Duration::from_mins(15);

/// The shortest a sign-in link is made to last: a mail takes that long to
/// arrive.
pub const FEWEST_MAGIC_LASTS: Duration = Duration::from_mins(1);

/// The longest a sign-in link is made to last: a link that signs in
/// whoever holds it is no credential to keep.
pub const MOST_MAGIC_LASTS: Duration = Duration::from_hours(1);

/// The subject of the token signed for an address nobody signs in by,
/// which is let go as it is made.
const NOBODY: &str = "-";

/// The member of a link's record that holds the address it was sent to:
/// empty for one that was sent to nobody.
const ADDRESS: &str = "address";

/// The hosts a callback is addressed at over `http`: this machine, as an
/// application under development is served.
const LOCAL: [&str; 2] = ["localhost", "127.0.0.1"];

/// What setting the refusal of keys that read no link names.
const KEYS: &str = "link's keys";

/// What setting the refusal of a token that could not be signed names.
const SIGNING: &str = "link's signing";

/// What setting the refusal of a subject no token carries names.
const SUBJECT: &str = "link's subject";

/// What setting the refusal of a callback no link is addressed at names.
const CALLBACK: &str = "link's callback";

/// What setting the refusal of a lifetime outside its bounds names.
const LASTS: &str = "link's lifetime";

/// The refusal of a link that carries no token, or two.
const UNREAD: SignInRefusal = SignInRefusal::Link {
    reason: Unusable::Refused(Kind::Malformed),
};

/// Why a sign-in link can no longer be used: for the application's log,
/// and never for whoever followed it, who is told the same of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unusable {
    /// `lunarlight-token` refused it: it is malformed, forged, made for
    /// another purpose, out of its time, or is not kept: it was followed
    /// before, or never sent by [`MagicLinks::ask`].
    Refused(Kind),
    /// It was made no later than its subject's sessions were last all
    /// ended, as by a password that was reset.
    Ended,
    /// The address it was sent to signs in somebody else by now, or nobody:
    /// its subject left it.
    Left,
    /// It names nobody to sign in: a token of this purpose that the
    /// application made another way.
    Nobody,
}

impl Unusable {
    /// Its name, in `snake_case`: the token's own kind, `ended`, `left` or
    /// `nobody`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused(kind) => kind.name(),
            Self::Ended => "ended",
            Self::Left => "left",
            Self::Nobody => "nobody",
        }
    }
}

/// The ports a sign-in link's work is done through, as a handler holds
/// them in its context: who may sign in, the store limits and links are
/// kept in, what signs and checks a token, the source of nonces and
/// session ids, and the clock.
///
/// Its `Debug` shows none of them.
pub struct LinkPorts<'p, A: ?Sized, K: ?Sized, S: ?Sized, R: ?Sized, C: ?Sized> {
    /// Who may sign in by an address.
    pub addresses: &'p A,
    /// The store a limit's count, a link and a session are kept in.
    pub kv: &'p K,
    /// What signs a link's token as it is asked for, and checks it as it
    /// is followed.
    pub crypto: &'p S,
    /// Where a token's nonce and a session's id are drawn from.
    pub random: &'p R,
    /// The time a limit is judged by, and a link and a session end at.
    pub clock: &'p C,
}

impl<A: ?Sized, K: ?Sized, S: ?Sized, R: ?Sized, C: ?Sized> fmt::Debug
    for LinkPorts<'_, A, K, S, R, C>
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LinkPorts").finish_non_exhaustive()
    }
}

/// How a person signs in by a link: the key its token is signed with and
/// the keys it is read under, the callback it is addressed at, what its
/// mail says, how long it lasts, and how many an address and a client
/// are let ask for.
#[derive(Debug, Clone)]
pub struct MagicLinks {
    signing: Signing,
    keys: Keys,
    callback: String,
    mail: Mails,
    lasts: Duration,
    mails: Limit,
    clients: Limit,
    limits: Vec<String>,
    sent: Place,
}

/// A link that stands, as it was read.
struct Standing {
    claims: Claims,
    proving: Proving,
    /// Where the link is kept until it is spent.
    key: Vec<String>,
    kept: Stamped,
}

impl MagicLinks {
    /// Links signed with `signing` and read under `keys`, addressed at
    /// `callback`, the application's own route that opens one, and sent
    /// in the mail `mail`.
    ///
    /// A link lasts [`MAGIC_LASTS`]. Each address is let three at once
    /// and one more every ten minutes, and each client ten at once and
    /// one more a minute. What is kept is below [`PREFIX`](crate::PREFIX)
    /// in the store.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `keys` holds no key of the id
    /// `signing` signs under, so that no link made here would open; and
    /// where `callback` is no address of `https`, or of `http` at
    /// `localhost` or `127.0.0.1`, or holds a fragment, which would hold
    /// the token back from the application.
    pub fn new(
        signing: Signing,
        keys: Keys,
        callback: &str,
        mail: LinkMail,
    ) -> Result<Self, SignInRefusal> {
        if !keys.ids().any(|id| id == signing.id()) {
            return Err(SignInRefusal::Setting { what: KEYS });
        }
        if !addressed(callback) {
            return Err(SignInRefusal::Setting { what: CALLBACK });
        }
        Ok(Self {
            signing,
            keys,
            callback: callback.to_owned(),
            mail: Mails::new(mail),
            lasts: MAGIC_LASTS,
            mails: Limit::new(
                "magic-link-mail",
                Rate::every(Duration::from_mins(10)).burst(3),
            ),
            clients: Limit::new(
                "magic-link-client",
                Rate::every(Duration::from_mins(1)).burst(10),
            ),
            limits: limited::below(crate::PREFIX),
            sent: Place::new(crate::PREFIX, kind::LINK),
        })
    }

    /// The same, its mail saying `mail` to whoever asks in `language`, by its
    /// tag or by one it is the beginning of. Anybody else is sent the mail the
    /// links were made with.
    ///
    /// The language is the one [`Outbox::read_in`] was told of the request: a
    /// link is asked for on a page, and its reader is at that page still.
    #[must_use]
    pub fn also(mut self, language: &Tag, mail: LinkMail) -> Self {
        self.mail.also(language, mail);
        self
    }

    /// A link lasting `lasts`, its whole seconds, from when it is asked
    /// for. It is read with `lunarlight-token`'s leeway for a clock that
    /// is off, a minute.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Setting`] where `lasts` is shorter than
    /// [`FEWEST_MAGIC_LASTS`] or longer than [`MOST_MAGIC_LASTS`].
    pub fn lasts(self, lasts: Duration) -> Result<Self, SignInRefusal> {
        if !(FEWEST_MAGIC_LASTS..=MOST_MAGIC_LASTS).contains(&lasts) {
            return Err(SignInRefusal::Setting { what: LASTS });
        }
        Ok(Self { lasts, ..self })
    }

    /// Each address held to `rate` in the links asked for it.
    #[must_use]
    pub fn mails(mut self, rate: Rate) -> Self {
        self.mails = limited::rated(&self.mails, rate);
        self
    }

    /// Each client held to `rate` in the links it asks for, whichever
    /// addresses it asks for.
    #[must_use]
    pub fn clients(mut self, rate: Rate) -> Self {
        self.clients = limited::rated(&self.clients, rate);
        self
    }

    /// Its links and its limits kept below `prefix` in the store,
    /// beside what else the application keeps there.
    #[must_use]
    pub fn prefix(self, prefix: &str) -> Self {
        Self {
            limits: limited::below(prefix),
            sent: self.sent.below(prefix),
            ..self
        }
    }

    /// A link asked for by `address`, from the client `client` names, its
    /// address or the network it is in, where the host names one: where the
    /// application's `addresses` say somebody signs in by it,
    /// [`Notice::SignIn`] is put in `outbox` for the address, to be sent
    /// once this is answered. The answer is the same where nobody does, and
    /// where the notice could not be sent.
    ///
    /// The address and the client are each counted against their limit
    /// before anything is looked up, so a limit says nothing of an
    /// address either. A client past its limit is counted against no
    /// address, so it uses up nobody's mails. A request whose host names
    /// no client is held to its address's limit alone.
    ///
    /// A token is signed, its hash kept and the mail written whoever the
    /// address is of, as the crate's documentation says: what is made for
    /// nobody is let go, and what is kept of it opens nothing.
    ///
    /// The address is kept beside the hash, so that the link opens for as
    /// long as its subject signs in by that address, and no longer.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Address`] where the address is none;
    /// [`SignInRefusal::Throttled`] past the address's or the client's
    /// limit; [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where
    /// either did not answer; [`SignInRefusal::Unrandom`] where no nonce
    /// could be drawn; and [`SignInRefusal::Setting`] where the token could
    /// not be signed, or the subject `addresses` answered is none a token
    /// carries, which is said of an address that signs somebody in alone.
    pub async fn ask<A, K, S, R, C>(
        &self,
        ports: &LinkPorts<'_, A, K, S, R, C>,
        outbox: &Outbox,
        address: &str,
        client: Option<&str>,
    ) -> Result<(), SignInRefusal>
    where
        A: Addresses + ?Sized,
        K: Kv + Current + ?Sized,
        S: Signer + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let name = named(address).ok_or(SignInRefusal::Address)?;
        let by_address = limited::by_address(&name);
        let by_client = client.map(limited::by_client);
        let mut chain = vec![(&self.mails, by_address.as_str())];
        if let Some(client) = &by_client {
            chain.push((&self.clients, client.as_str()));
        }
        limited::held(ports.kv, ports.clock, &self.limits, &chain).await?;
        let found = ports.addresses.subject(&name).await.map_err(unkept)?;
        let mint = Mint::new(MAGIC_PURPOSE, self.lasts).subject(found.as_deref().unwrap_or(NOBODY));
        let minted = self
            .signing
            .mint(ports.crypto, ports.random, ports.clock, &mint)
            .await
            .map_err(|error| unsigned(error.reason()))?;
        let sent_to = found.as_ref().map_or("", |_| name.as_str());
        let record = Link::ending(
            vec![(ADDRESS, New::String(sent_to))],
            whole_second(minted.expires()),
        );
        kept::put(ports.kv, &self.sent.of_hash(minted.hash()), record).await?;
        let mail = self.mail.of(outbox.language());
        let letter = mail.written(self.link(minted.token().expose()));
        if found.is_some() {
            outbox.put(Notice::SignIn {
                to: name.into(),
                letter: Box::new(letter),
                lasts: self.lasts,
            });
        }
        Ok(())
    }

    /// Whom the link `followed` carries would sign in, as its subject,
    /// with nothing spent: for the page that asks before it signs in.
    ///
    /// A link that passes here may be spent by another request before
    /// [`open`](Self::open) is asked, which then refuses it.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open) says, but for a session's.
    pub async fn check<A, K, S, R, C>(
        &self,
        ports: &LinkPorts<'_, A, K, S, R, C>,
        sessions: &Sessions,
        followed: &Followed,
    ) -> Result<String, SignInRefusal>
    where
        A: Addresses + ?Sized,
        K: Kv + Current + ?Sized,
        S: Verifier + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let standing = self.read(ports, sessions, followed).await?;
        Ok(standing.proving.subject().to_owned())
    }

    /// The link `followed` carries opened: a session begun for its
    /// subject under a new id, and the session the browser carried
    /// ended, as [`Sessions::start`] does.
    ///
    /// The link is spent before the session is begun: what is kept of it is
    /// removed, in one step that the first request to carry it makes, so of
    /// any number of requests one is signed in. A link whose session could not be
    /// begun, where the store did not answer, is given back, to be
    /// followed again until its time is up: none is spent on an outage.
    ///
    /// A link made no later than its subject's sessions were last all
    /// ended, as [`Sessions::end_all`] ends them, opens nothing: a
    /// password reset, or a sign-out everywhere, ends the links asked
    /// for before it. A link made in the second they were ended is among
    /// those, since nothing says which came first.
    ///
    /// Nor does one whose address signs its subject in no more, as the
    /// [`Addresses`] are asked again: whoever reads the mailbox a person left
    /// is not to have their account by a link that was sent there.
    ///
    /// An account with a second factor is not signed in here, and its link is
    /// given back: an application whose accounts may have one takes
    /// [`prove`](Self::prove).
    ///
    /// What is kept of a link that waits is its token's SHA-256, the address
    /// it was sent to and the second its time is up. Nothing is kept of a
    /// spent one, so a store that lost a link opens nothing by it.
    ///
    /// # Errors
    ///
    /// [`SignInRefusal::Link`] where the link can no longer be used,
    /// whatever the reason, which its [`Unusable`] names for the log;
    /// [`SignInRefusal::Accounts`] and [`SignInRefusal::Store`] where either
    /// did not answer, the link then as it was;
    /// [`SignInRefusal::Unrandom`] where no id could be drawn; and
    /// [`SignInRefusal::Setting`] where the token could not be checked
    /// with its key, or the account has a second factor.
    pub async fn open<A, K, S, R, C>(
        &self,
        ports: &LinkPorts<'_, A, K, S, R, C>,
        sessions: &Sessions,
        followed: &Followed,
    ) -> Result<Started, SignInRefusal>
    where
        A: Addresses + ?Sized,
        K: Kv + Current + ?Sized,
        S: Verifier + ?Sized,
        R: Random + ?Sized,
        C: Clock + ?Sized,
    {
        let (key, record, proven) = self.spend(ports, sessions, followed).await?;
        let started = sessions.start(
            ports.kv,
            ports.random,
            ports.clock,
            &followed.headers,
            &proven,
        );
        match started.await {
            Ok(started) => Ok(started),
            Err(refused) => {
                // Whether it went back or not, what is answered is why
                // nobody was signed in.
                let _ = kept::put(ports.kv, &key, record).await;
                Err(refused)
            }
        }
    }

    /// Whom the link `followed` carries signs in, the link spent and no
    /// session begun: for an application whose accounts may have a second
    /// factor, which hands what is answered to
    /// [`SecondFactor::begin`](crate::SecondFactor::begin).
    ///
    /// The link is spent whatever comes after it, so one whose half sign-in
    /// could not be begun is asked for again.
    ///
    /// # Errors
    ///
    /// As [`open`](Self::open) says, but for a session's.
    pub async fn prove<A, K, S, R, C>(
        &self,
        ports: &LinkPorts<'_, A, K, S, R, C>,
        sessions: &Sessions,
        followed: &Followed,
    ) -> Result<Proven, SignInRefusal>
    where
        A: Addresses + ?Sized,
        K: Kv + Current + ?Sized,
        S: Verifier + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let (_, _, proven) = self.spend(ports, sessions, followed).await?;
        Ok(proven)
    }

    /// The link `followed` carries, spent: the key it was kept by, what was
    /// kept there, and whom it signs in. Of requests that carry one link, one
    /// is answered.
    async fn spend<A, K, S, R, C>(
        &self,
        ports: &LinkPorts<'_, A, K, S, R, C>,
        sessions: &Sessions,
        followed: &Followed,
    ) -> Result<(Vec<String>, String, Proven), SignInRefusal>
    where
        A: Addresses + ?Sized,
        K: Kv + Current + ?Sized,
        S: Verifier + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let Standing {
            claims,
            proving,
            key,
            kept,
        } = self.read(ports, sessions, followed).await?;
        let removed = ports.kv.delete_if(&key, kept.versionstamp).await;
        let first = removed.map_err(|error| stored(&error))?;
        claims.once(first).map_err(|error| unread(error.reason()))?;
        // It was read as text, or the link would not stand.
        let record = String::from_utf8(kept.value).map_err(|_| unread(Kind::AlreadyUsed))?;
        Ok((key, record, proving.held()))
    }

    /// What the token `followed` carries claims, and the subject it would
    /// sign in, where it is a link of this application's that stands. Whether
    /// it does is judged by one read of the subject's sessions, whose number
    /// goes along: sessions ended after it end the one the link begins. Whose
    /// the address is, is asked after it too.
    async fn read<A, K, S, R, C>(
        &self,
        ports: &LinkPorts<'_, A, K, S, R, C>,
        sessions: &Sessions,
        followed: &Followed,
    ) -> Result<Standing, SignInRefusal>
    where
        A: Addresses + ?Sized,
        K: Kv + Current + ?Sized,
        S: Verifier + ?Sized,
        R: ?Sized,
        C: Clock + ?Sized,
    {
        let presented = followed.presented.as_ref().ok_or(UNREAD)?;
        let expect = Expect::new(MAGIC_PURPOSE);
        let claims = self
            .keys
            .read(ports.crypto, ports.clock, presented.expose(), &expect)
            .await
            .map_err(|error| unread(error.reason()))?;
        let nobody = SignInRefusal::Link {
            reason: Unusable::Nobody,
        };
        let subject = claims.subject().ok_or(nobody)?;
        let proving = sessions.proving(ports.kv, subject).await?;
        let issued = whole_second(claims.issued());
        if proving.ended().is_some_and(|ended| issued <= ended) {
            return Err(SignInRefusal::Link {
                reason: Unusable::Ended,
            });
        }
        let key = self.sent.of_hash(claims.spend().hash());
        let kept = kept::read(ports.kv, &key).await?;
        let kept = kept.ok_or(unread(Kind::AlreadyUsed))?;
        let sent_to = addressee(&kept.value).ok_or(unread(Kind::AlreadyUsed))?;
        let signs_in = ports.addresses.subject(&sent_to).await.map_err(unkept)?;
        if signs_in.as_deref() != Some(proving.subject()) {
            return Err(SignInRefusal::Link {
                reason: Unusable::Left,
            });
        }
        Ok(Standing {
            claims,
            proving,
            key,
            kept,
        })
    }

    /// The address a person follows to present `token`: the callback,
    /// with the token as its parameter.
    fn link(&self, token: &str) -> Secret<String> {
        let joint = if self.callback.contains('?') {
            '&'
        } else {
            '?'
        };
        let callback = &self.callback;
        Secret::new(format!("{callback}{joint}{MAGIC_PARAMETER}={token}"))
    }
}

/// The address a link was sent to, as `kept` says.
fn addressee(kept: &[u8]) -> Option<String> {
    let record = Record::read(std::str::from_utf8(kept).ok()?)?;
    record.text(ADDRESS).map(str::to_owned)
}

/// Whether a link is addressed at `callback`: an address of `https`, or
/// of `http` at this machine, with no fragment.
fn addressed(callback: &str) -> bool {
    let Ok(address) = callback.parse::<Uri>() else {
        return false;
    };
    let local = address.host().is_some_and(|host| LOCAL.contains(&host));
    let scheme = address.scheme_str();
    !callback.contains('#') && (scheme == Some("https") || (scheme == Some("http") && local))
}

/// A token `lunarlight-token` would not sign, as a refusal.
const fn unsigned(reason: Kind) -> SignInRefusal {
    match reason {
        Kind::Unrandom => SignInRefusal::Unrandom,
        Kind::BadSubject => SignInRefusal::Setting { what: SUBJECT },
        _ => SignInRefusal::Setting { what: SIGNING },
    }
}

/// A token `lunarlight-token` did not take, as a refusal: the link's own
/// where the token is refused, and the application's where its key could
/// not check one.
const fn unread(reason: Kind) -> SignInRefusal {
    if reason.refused() {
        SignInRefusal::Link {
            reason: Unusable::Refused(reason),
        }
    } else {
        SignInRefusal::Setting { what: KEYS }
    }
}

/// What a browser followed a sign-in link with: the token its address
/// carries, and its headers, which carry the session it has, where it has
/// one.
///
/// It is read from the request's query. A request that carries the token
/// another way, as the form of the page
/// that asks first posts it, is read with [`Followed::carrying`]. Its
/// `Debug` shows neither.
#[derive(Clone, PartialEq, Eq)]
pub struct Followed {
    presented: Option<Secret<String>>,
    headers: HeaderMap,
}

impl Followed {
    /// What a request for `target` with `headers` followed: the token
    /// its query names once as [`MAGIC_PARAMETER`]. A query that names
    /// none, or two, carries no link that can be used.
    #[must_use]
    pub fn new(target: &Uri, headers: &HeaderMap) -> Self {
        let named = format!("{MAGIC_PARAMETER}=");
        let mut carried = target
            .query()
            .unwrap_or_default()
            .split('&')
            .filter_map(|pair| pair.strip_prefix(named.as_str()));
        let presented = match (carried.next(), carried.next()) {
            (Some(one), None) => Some(Secret::new(one.to_owned())),
            _ => None,
        };
        Self {
            presented,
            headers: headers.clone(),
        }
    }

    /// What a request with `headers` followed, where it carries `link`,
    /// the token alone, outside its address: in a form's field.
    #[must_use]
    pub fn carrying(link: Secret<String>, headers: &HeaderMap) -> Self {
        Self {
            presented: Some(link),
            headers: headers.clone(),
        }
    }
}

impl fmt::Debug for Followed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Followed").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;

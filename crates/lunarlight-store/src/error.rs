//! Why a store did not do what it was asked.

use std::error::Error;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

use crate::messages;
use crate::said::Said;

/// What a store's error came from, shared by its clones.
type Source = Arc<dyn Error + Send + Sync + 'static>;

/// Which side a store failed on.
///
/// What tells them apart is what may be done next. A store that could not
/// be reached may answer the same question later, one that refused it will
/// refuse it again, and one whose address could not be read was never asked,
/// and is not until the address is another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FailedKind {
    /// The store could not be reached, was busy for too long, or went away
    /// before it answered. A write may have been kept all the same.
    Unavailable,
    /// The store answered, and the answer was no: the statement is wrong, a
    /// constraint forbids it, or a value is more than it holds. Nothing was
    /// written.
    Refused,
    /// The address the store was given could not be read, so nothing was
    /// asked of it and nothing was written. The address may hold a login, so
    /// the reason quotes none of it, and a caller words this kind without
    /// reading it.
    Unaddressed,
    /// What stands where the store keeps a value is not one it wrote, as
    /// where another program wrote there: it is not read as a value, and
    /// is left as it is. A store that a stranger can write beside, such as
    /// a branch or a directory, tells it apart from [`Refused`], so a
    /// caller passes over the one key and goes on with the rest.
    ///
    /// [`Refused`]: Self::Refused
    Foreign,
    /// The server that answered is a standby, which follows the one written
    /// to and may answer what was there before. Nothing was asked of it, so
    /// nothing was read late and nothing was written. An address that names
    /// the primary mends it, and so does the standby's promotion.
    Standby,
}

impl FailedKind {
    /// The kind's name, in `snake_case`: the same in every language, whatever
    /// the message is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unavailable => "unavailable",
            Self::Refused => "refused",
            Self::Unaddressed => "unaddressed",
            Self::Foreign => "foreign",
            Self::Standby => "standby",
        }
    }
}

/// Why the connection closed that an error came after.
///
/// A connection closes because something said it would, or because nothing
/// was said at all: the database answered with an error that ended it, or the
/// driver found it gone, or the store waited for an answer that never came
/// and gave the connection up. A caller words the two apart, and the second
/// has no account to word it from, so it is told by its variant and how long
/// was waited, and never by the error's reason.
///
/// It is about the connection before, and not about the side the error
/// failed on: a login refused after a silent closing is still refused.
///
/// What was said may quote what a statement held, and is a [`Said`], whose
/// `Debug` prints that as a marker; a silent closing holds a time alone.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Closing {
    /// What the database or the driver said as the connection closed: the
    /// server's error that ended it, or the driver's, whose message has its
    /// cause. It is boxed, so that a closing is small whichever it is.
    Said(Box<Said>),
    /// Nothing was said for `waited`, the longest the store waits for an
    /// answer of the kind it asked, so it gave the connection up.
    Silent {
        /// How long nothing was said before the connection was given up.
        waited: Duration,
    },
}

/// What was said is the closing's account.
impl From<Said> for Closing {
    fn from(said: Said) -> Self {
        Self::Said(Box::new(said))
    }
}

/// A store did not do what it was asked.
///
/// A driver's own account of a failure may quote the address it connected to,
/// login and all, so the reason is kept as a [`Quoted`], where what reads as a
/// credential is taken out of it. That is a net and not a licence: a value that
/// is nobody's password reads like any other word, so an adapter hands over no
/// text that a database may have put a value into.
///
/// What the driver said is kept as well, for a caller that words the error
/// itself: whole and structured in [`said`](Self::said), where what may quote
/// a value is a [`Secret`](lunarlight_secret::Secret), and as the driver's
/// error in [`source`](Error::source), where the chain is what an error
/// reporter prints. So an adapter puts in the chain only an error whose words
/// quote no value, and keeps what the database wrote in the account.
///
/// A store that holds a connection, and failed for want of one after its
/// last closed, keeps why that one closed as well, in
/// [`closing`](Self::closing): what failed is the new connection, and what an
/// operator looks into is why the old one went.
#[derive(Clone)]
pub struct StoreError {
    failed: FailedKind,
    reason: Quoted,
    said: Option<Box<Said>>,
    closing: Option<Closing>,
    source: Option<Source>,
}

impl StoreError {
    /// The store could not be reached, for `reason`.
    #[must_use]
    pub fn unavailable(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Unavailable, reason)
    }

    /// The store refused what it was asked, for `reason`.
    #[must_use]
    pub fn refused(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Refused, reason)
    }

    /// The store refused a key of no parts, at which no item is: every
    /// store refuses one in these words, so code that builds a key from a
    /// list that can be empty fails alike in a test and in production.
    #[must_use]
    pub fn partless() -> Self {
        Self::refused("a key has at least one part")
    }

    /// The address the store was given could not be read, for `reason`,
    /// which quotes nothing of the address.
    #[must_use]
    pub fn unaddressed(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Unaddressed, reason)
    }

    /// What stands where the store keeps a value is not one it wrote, for
    /// `reason`, which quotes none of it.
    #[must_use]
    pub fn foreign(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Foreign, reason)
    }

    /// The server that answered is a standby, as `reason` says.
    #[must_use]
    pub fn standby(reason: impl fmt::Display) -> Self {
        Self::new(FailedKind::Standby, reason)
    }

    /// The store failed on the side `failed` names, for `reason`: for what
    /// passes an error on with more said, on the side it failed on.
    #[must_use]
    pub fn new(failed: FailedKind, reason: impl fmt::Display) -> Self {
        Self {
            failed,
            reason: Quoted::new(reason),
            said: None,
            closing: None,
            source: None,
        }
    }

    /// The same error, with what the driver said of it.
    #[must_use]
    pub fn with_said(self, said: Said) -> Self {
        Self {
            said: Some(Box::new(said)),
            ..self
        }
    }

    /// The same error, with why the connection closed that this error came
    /// after: what the database or the driver said as it closed, as a
    /// [`Said`], or that nothing was said, as [`Closing::Silent`].
    #[must_use]
    pub fn with_closing(self, closing: impl Into<Closing>) -> Self {
        Self {
            closing: Some(closing.into()),
            ..self
        }
    }

    /// The same error, come from `source`: the driver's error, or what it came
    /// from in turn.
    ///
    /// The chain is printed by whatever reports an error, so `source` and
    /// every error under it quote no value: what may is kept in the
    /// [`Said`] instead.
    #[must_use]
    pub fn with_source(self, source: impl Into<Box<dyn Error + Send + Sync + 'static>>) -> Self {
        Self {
            source: Some(Arc::from(source.into())),
            ..self
        }
    }

    /// The same error for `reason`, with what the driver said and what it
    /// came from kept: for what says more of where it failed.
    #[must_use]
    pub fn with_reason(self, reason: impl fmt::Display) -> Self {
        Self {
            reason: Quoted::new(reason),
            ..self
        }
    }

    /// The same error, said of the statement at `place` of a transaction,
    /// counted from 1: its reason begins `statement 2: `, and what the
    /// driver said and what it came from are kept. A transaction fails at
    /// its first failing statement, and which one that was is what its
    /// caller looks for first.
    #[must_use]
    pub fn at_statement(self, place: usize) -> Self {
        let reason = format!("statement {place}: {}", self.reason());
        self.with_reason(reason)
    }

    /// Which side it failed on.
    #[must_use]
    pub const fn failed(&self) -> FailedKind {
        self.failed
    }

    /// Whether it failed as [`FailedKind::Refused`]: the store was reached,
    /// and would not do what it was asked.
    #[must_use]
    pub const fn is_refused(&self) -> bool {
        matches!(self.failed, FailedKind::Refused)
    }

    /// The error's kind, in `snake_case`: the name of the side it failed
    /// on, as [`FailedKind::name`] gives it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.failed.name()
    }

    /// Why, without any credential the store quoted.
    #[must_use]
    pub fn reason(&self) -> &str {
        self.reason.as_str()
    }

    /// What the driver said of it, where an adapter kept that.
    #[must_use]
    pub fn said(&self) -> Option<&Said> {
        self.said.as_deref()
    }

    /// What was said as the connection closed that this error came after,
    /// where an adapter kept that: the server's error that ended it, or the
    /// driver's, whose message has its cause. Nothing where nothing was said
    /// as it closed, which [`closing`](Self::closing) tells.
    #[must_use]
    pub fn closed(&self) -> Option<&Said> {
        match self.closing.as_ref() {
            Some(Closing::Said(said)) => Some(said),
            Some(Closing::Silent { .. }) | None => None,
        }
    }

    /// Why the connection closed that this error came after, where an adapter
    /// kept that: what was said as it closed, as [`closed`](Self::closed)
    /// gives it, or that nothing was said for so long that the store gave it
    /// up.
    #[must_use]
    pub fn closing(&self) -> Option<&Closing> {
        self.closing.as_ref()
    }
}

/// Two errors are one where they failed on one side, for one reason, with one
/// account of the driver's, after one closing. What they came from is the
/// driver's own value, which has no equality, and is not compared.
impl PartialEq for StoreError {
    fn eq(&self, other: &Self) -> bool {
        let one = (self.failed, &self.reason, &self.said, &self.closing);
        one == (other.failed, &other.reason, &other.said, &other.closing)
    }
}

impl Eq for StoreError {}

/// What it came from is told by its words, which quote no value; the account
/// prints what may quote one as a marker.
impl fmt::Debug for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let source = self.source.as_ref().map(ToString::to_string);
        f.debug_struct("StoreError")
            .field("failed", &self.failed)
            .field("reason", &self.reason)
            .field("said", &self.said)
            .field("closing", &self.closing)
            .field("source", &source)
            .finish()
    }
}

impl StoreError {
    fn message(&self) -> Message<'_> {
        let reason = self.reason();
        match self.failed {
            FailedKind::Unavailable => messages::failed_unavailable(reason),
            FailedKind::Refused => messages::failed_refused(reason),
            FailedKind::Unaddressed => messages::failed_unaddressed(reason),
            FailedKind::Foreign => messages::failed_foreign(reason),
            FailedKind::Standby => messages::failed_standby(reason),
        }
    }
}

lunarlight_said::says!(StoreError);

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source
            .as_deref()
            .map(|source| source as &(dyn Error + 'static))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_secret::Secret;

    use crate::testing::a_credential;

    #[test]
    fn an_error_says_which_side_failed_and_why() {
        let away = StoreError::unavailable("no answer in 5s");
        assert_eq!(away.failed(), FailedKind::Unavailable);
        assert_eq!(away.kind(), "unavailable");
        assert_eq!(away.reason(), "no answer in 5s");
        assert_eq!(
            away.to_string(),
            "the store could not be reached: no answer in 5s"
        );
        let refused = StoreError::refused("no such table: notes");
        assert_eq!(refused.failed(), FailedKind::Refused);
        assert!(refused.is_refused());
        assert!(!away.is_refused());
        assert_eq!(refused.kind(), "refused");
        assert_eq!(refused.failed().name(), refused.kind());
        assert_eq!(
            refused.to_string(),
            "the store refused: no such table: notes"
        );
        let unaddressed = StoreError::unaddressed("DATABASE_URL is not an address");
        assert_eq!(unaddressed.failed(), FailedKind::Unaddressed);
        assert_eq!(unaddressed.kind(), "unaddressed");
        assert_eq!(
            unaddressed.to_string(),
            "the store's address could not be read: DATABASE_URL is not an address"
        );
        let foreign = StoreError::foreign("the file holds no stamp");
        assert_eq!(foreign.failed(), FailedKind::Foreign);
        assert_eq!(foreign.kind(), "foreign");
        assert_eq!(
            foreign.to_string(),
            "what is kept there is not the store's: the file holds no stamp"
        );
        let standby = StoreError::standby("it is in recovery");
        assert_eq!(standby.failed(), FailedKind::Standby);
        assert_eq!(standby.kind(), "standby");
        assert_eq!(
            standby.to_string(),
            "the store's server is not the one written to: it is in recovery"
        );
        for error in [away, refused, unaddressed, foreign, standby] {
            assert_eq!(
                lunarlight_said::Says::said(&error).json(),
                format!(
                    r#"{{"id":"store.failed.{}","arguments":{{"reason":null}}}}"#,
                    error.kind()
                )
            );
        }
    }

    #[test]
    fn an_error_is_made_on_the_side_it_is_named() {
        for failed in [
            FailedKind::Unavailable,
            FailedKind::Refused,
            FailedKind::Unaddressed,
            FailedKind::Foreign,
            FailedKind::Standby,
        ] {
            let error = StoreError::new(failed, format_args!("statement {}: busy", 2));
            assert_eq!(error.failed(), failed);
            assert_eq!(error.reason(), "statement 2: busy");
        }
        assert_eq!(
            StoreError::new(FailedKind::Refused, "no"),
            StoreError::refused("no")
        );
        assert_eq!(
            StoreError::new(FailedKind::Unaddressed, "no"),
            StoreError::unaddressed("no")
        );
        assert_eq!(
            StoreError::new(FailedKind::Foreign, "no"),
            StoreError::foreign("no")
        );
        assert_eq!(
            StoreError::new(FailedKind::Standby, "no"),
            StoreError::standby("no")
        );
    }

    #[test]
    fn an_error_is_said_of_the_statement_it_failed_at() {
        let said = Said::new("database is locked");
        let busy = StoreError::unavailable("busy")
            .with_said(said.clone())
            .with_source(std::io::Error::other("locked"));
        let placed = busy.at_statement(3);
        assert_eq!(placed.reason(), "statement 3: busy");
        assert_eq!(placed.failed(), FailedKind::Unavailable);
        assert_eq!(placed.said(), Some(&said));
        assert!(placed.source().is_some());
        let twice = StoreError::refused("no").at_statement(1).at_statement(2);
        assert_eq!(twice.reason(), "statement 2: statement 1: no");
    }

    #[test]
    fn what_the_driver_said_and_what_it_came_from_are_kept() {
        let io = std::io::Error::other("connection reset by peer");
        let said = Said::new("error communicating with the server").with_sqlstate("08006");
        let error = StoreError::unavailable("statement 1: error 08006")
            .with_said(said.clone())
            .with_source(io);
        assert_eq!(error.said(), Some(&said));
        let source = error.source().map(ToString::to_string);
        assert_eq!(source.as_deref(), Some("connection reset by peer"));
        let reworded = error.clone().with_reason("the connection ended");
        assert_eq!(reworded.reason(), "the connection ended");
        assert_eq!(reworded.said(), Some(&said));
        assert!(reworded.source().is_some());
        assert_eq!(reworded.failed(), FailedKind::Unavailable);
        let printed = format!("{error:?}");
        assert!(printed.contains("connection reset by peer"), "{printed}");
        assert!(printed.contains("08006"), "{printed}");
    }

    #[test]
    fn errors_are_alike_whatever_they_came_from() {
        let bare = StoreError::refused("no");
        assert_eq!(bare.said(), None);
        assert!(bare.source().is_none());
        assert_eq!(bare.clone().with_source("the driver's"), bare);
        assert_ne!(bare.clone().with_said(Said::new("no")), bare);
        assert_ne!(bare.clone().with_closing(Said::new("no")), bare);
        assert_ne!(StoreError::unavailable("no"), bare);
        assert_ne!(StoreError::unaddressed("no"), bare);
        assert_ne!(StoreError::refused("yes"), bare);
    }

    #[test]
    fn why_the_connection_closed_is_kept_beside_what_failed_after() {
        let ended = Said::new("terminating connection due to administrator command")
            .with_severity("FATAL")
            .with_sqlstate("57P01");
        let refused = Said::new("password authentication failed").with_sqlstate("28P01");
        let error = StoreError::refused("the connection ended (error 57P01)")
            .with_said(refused.clone())
            .with_closing(ended.clone());
        assert_eq!(error.closed(), Some(&ended));
        assert_eq!(error.closing(), Some(&Closing::from(ended.clone())));
        assert_eq!(error.said(), Some(&refused));
        assert_eq!(StoreError::refused("no").closed(), None);
        assert_eq!(StoreError::refused("no").closing(), None);
        let reworded = error.clone().with_reason("and again");
        assert_eq!(reworded.closed(), Some(&ended));
        let printed = format!("{error:?}");
        assert!(printed.contains("57P01"), "{printed}");
        assert!(printed.contains("FATAL"), "{printed}");
    }

    #[test]
    fn a_connection_that_closed_with_nothing_said_is_told_by_its_closing() {
        let waited = Duration::from_secs(40);
        let silent = Closing::Silent { waited };
        let error = StoreError::refused("the connection ended and could not be made again")
            .with_said(Said::new("password authentication failed").with_sqlstate("28P01"))
            .with_closing(silent.clone());
        assert_eq!(error.closing(), Some(&silent));
        // Nothing was said, so there is no account of it, and the side it
        // failed on is the new connection's.
        assert_eq!(error.closed(), None);
        assert_eq!(error.failed(), FailedKind::Refused);
        assert_eq!(error.clone().with_reason("again").closing(), Some(&silent));
        let said = error.clone().with_closing(Said::new("connection closed"));
        assert_ne!(said, error);
        let closed = Closing::from(Said::new("connection closed"));
        assert_eq!(said.closing(), Some(&closed));
        let longer = Closing::Silent {
            waited: Duration::from_millis(40_001),
        };
        assert_ne!(error.clone().with_closing(longer), error);
        let printed = format!("{error:?}");
        assert!(printed.contains("Silent { waited: 40s }"), "{printed}");
    }

    #[test]
    fn what_the_server_echoed_is_neither_displayed_nor_debugged() {
        let login = a_credential();
        let said = Said::new(format!("invalid input: \"{login}\""))
            .with_detail(format!("Key (token)=({login}) already exists."));
        let ended = Said::new(format!("role \"{login}\" is gone")).with_severity("FATAL");
        let error = StoreError::refused("statement 1: error 23505")
            .with_said(said)
            .with_closing(ended);
        let printed = format!("{error} {error:?}");
        assert!(!printed.contains(&login), "{printed}");
        let detail = error.said().and_then(Said::detail).map(Secret::expose);
        assert!(detail.is_some_and(|detail| detail.contains(&login)));
    }

    #[test]
    fn a_login_a_driver_quotes_is_taken_out() {
        let login = a_credential();
        for error in [
            StoreError::unavailable(format_args!("postgres://ada:{login}@db.example is down")),
            StoreError::refused(format_args!("password={login} is wrong")),
            StoreError::unaddressed(format_args!("postgres://ada:{login}@db is not one")),
            StoreError::foreign(format_args!("password={login} is not a value")),
        ] {
            let said = format!("{error} {error:?}");
            assert!(!said.contains(&login), "{said}");
            assert!(said.contains("[REDACTED"), "{said}");
        }
    }
}

//! Why a mailer was not made, or a mail not sent.

use std::fmt;
use std::time::Duration;

use lunarlight_mail::vendors;
use lunarlight_pace::Failure;

/// What went wrong.
///
/// None of them holds what was refused: an address, a link and a
/// provider's words are the application's, a person's or the provider's,
/// so an error names its kind and what `lunarlight-mail` says of it, which
/// repeats none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum MailErrorKind {
    /// The domain a message's id is written at is no host name.
    BadDomain,
    /// The SMTP server's host is neither a host name nor an address, its
    /// port is 0, or the name the client greets it with is neither a host
    /// name nor an address literal.
    BadServer,
    /// The mail is sent through no provider: the list of them is empty.
    NoProvider,
    /// A provider's request is one its caller signs, which nothing here
    /// does: Amazon SES's.
    Unsigned,
    /// The address a notice's link is written at is not `https`, or
    /// `http` to this machine, or holds a login or a fragment.
    BadCallback,
    /// A wording that carries a link has a part with no place for it.
    Unmarked,
    /// A wording that carries no link has a part with a place for one.
    Marked,
    /// A notice has no wording to be written from.
    Unworded,
    /// The mail is one `lunarlight-mail` does not write: an address that
    /// is none, no recipient or too many, one named twice, or more bytes
    /// than a message may be.
    BadMail,
    /// No random bytes could be drawn for the message's id.
    Unrandom,
    /// The mail was written and not sent: the SMTP server or every
    /// provider refused it, or did not answer.
    Undelivered,
}

impl MailErrorKind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the sentence is worded as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::BadDomain => "bad_domain",
            Self::BadServer => "bad_server",
            Self::NoProvider => "no_provider",
            Self::Unsigned => "unsigned",
            Self::BadCallback => "bad_callback",
            Self::Unmarked => "unmarked",
            Self::Marked => "marked",
            Self::Unworded => "unworded",
            Self::BadMail => "bad_mail",
            Self::Unrandom => "unrandom",
            Self::Undelivered => "undelivered",
        }
    }
}

impl fmt::Display for MailErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BadDomain => "the domain a message's id is written at is no host name",
            Self::BadServer => {
                "the SMTP server's host, its port or the name it is greeted with is none"
            }
            Self::NoProvider => "the mail is sent through no provider",
            Self::Unsigned => {
                "a request to Amazon SES is signed by its caller, which a mailer does not do"
            }
            Self::BadCallback => {
                "the address a link is written at is not https, or http to this machine, or \
                 holds a login or a fragment"
            }
            Self::Unmarked => "a wording that carries a link has a part with no place for it",
            Self::Marked => "a wording that carries no link has a part with a place for one",
            Self::Unworded => "a notice has no wording",
            Self::BadMail => "the mail is not one that is written",
            Self::Unrandom => "no random bytes could be drawn for the message's id",
            Self::Undelivered => "the mail was not sent",
        })
    }
}

/// What of the work below an error keeps.
#[derive(Clone, PartialEq, Eq)]
enum Cause {
    /// Nothing: the kind says it all.
    None,
    /// Whether a transport of the application's own may pass later.
    Own(bool),
    /// What `lunarlight-mail` refused, or how its delivery failed. Boxed,
    /// so that an error is as small as one that holds none.
    Engine(Box<lunarlight_mail::Error>),
    /// Why each provider asked did not take the mail, in turn.
    Providers(Vec<vendors::Error>),
}

/// Why a mailer was not made, a wording not taken or a mail not sent: the
/// kind, the notice it is about where it is about one, and what
/// `lunarlight-mail` said of it.
///
/// Its `Display` and its `Debug` are the kind's sentence and
/// `lunarlight-mail`'s own, which name a stage, a code, a provider and a
/// size, and never an address, a link or a server's words: either is
/// written to a log as it is.
#[derive(Clone, PartialEq, Eq)]
pub struct MailError {
    kind: MailErrorKind,
    notice: Option<&'static str>,
    cause: Cause,
}

impl MailError {
    /// An error of `kind` that holds nothing else.
    pub(crate) const fn new(kind: MailErrorKind) -> Self {
        Self {
            kind,
            notice: None,
            cause: Cause::None,
        }
    }

    /// An error of `kind`, for what `lunarlight-mail` said in `cause`.
    pub(crate) fn said(kind: MailErrorKind, cause: lunarlight_mail::Error) -> Self {
        Self {
            cause: Cause::Engine(Box::new(cause)),
            ..Self::new(kind)
        }
    }

    /// A mail every provider asked left unsent, each for its reason in
    /// `refusals`.
    pub(crate) fn refused(refusals: Vec<vendors::Error>) -> Self {
        Self {
            kind: MailErrorKind::Undelivered,
            notice: None,
            cause: Cause::Providers(refusals),
        }
    }

    /// The notice `notice`, by the word its sender calls it, has no
    /// wording to be written from.
    #[must_use]
    pub const fn unworded(notice: &'static str) -> Self {
        Self {
            kind: MailErrorKind::Unworded,
            notice: Some(notice),
            cause: Cause::None,
        }
    }

    /// A mail that a transport of the application's own did not send:
    /// `again` says whether the same mail may pass if it is sent later, as
    /// [`transient`](Self::transient) then answers.
    #[must_use]
    pub const fn undelivered(again: bool) -> Self {
        Self {
            kind: MailErrorKind::Undelivered,
            notice: None,
            cause: Cause::Own(again),
        }
    }

    /// Why, as one of its kinds.
    #[must_use]
    pub const fn reason(&self) -> MailErrorKind {
        self.kind
    }

    /// The kind's name, the one a caller matches: as
    /// [`MailErrorKind::name`] says.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The kind of the notice that has no wording, where the error is
    /// about one: `verify`, `reset` or `taken`, or the word a sender of
    /// others calls it.
    #[must_use]
    pub const fn notice(&self) -> Option<&'static str> {
        self.notice
    }

    /// What `lunarlight-mail` refused, or how its delivery over SMTP
    /// failed, where that is the reason: its kind, the stage of the
    /// dialogue, the server's codes and the sizes that did not fit.
    #[must_use]
    pub fn engine(&self) -> Option<&lunarlight_mail::Error> {
        match &self.cause {
            Cause::Engine(error) => Some(error.as_ref()),
            Cause::None | Cause::Own(_) | Cause::Providers(_) => None,
        }
    }

    /// Why each provider asked did not take the mail, in the order they
    /// were asked; none where no provider was asked.
    #[must_use]
    pub fn providers(&self) -> &[vendors::Error] {
        match &self.cause {
            Cause::Providers(refusals) => refusals,
            Cause::None | Cause::Own(_) | Cause::Engine(_) => &[],
        }
    }

    /// Whether the same mail may pass if it is sent again later: the SMTP
    /// server answered with a transient failure, or its connection failed
    /// for a reason other than one that refuses it again; or a provider
    /// refused for its rate limit, failed on its side or went unanswered
    /// so. An error of any other kind is the application's to mend first.
    #[must_use]
    pub fn transient(&self) -> bool {
        match &self.cause {
            Cause::None => false,
            Cause::Own(again) => *again,
            Cause::Engine(error) => {
                let unanswered = error.unanswered();
                error.transient() || unanswered.is_some_and(|how| !how.refused_before_sending())
            }
            Cause::Providers(refusals) => refusals.iter().any(vendors::Error::transient),
        }
    }

    /// The shortest wait a provider asked for before it is asked again,
    /// where one named a wait.
    #[must_use]
    pub fn retry_after(&self) -> Option<Duration> {
        let waits = self.providers().iter();
        waits.filter_map(vendors::Error::retry_after).min()
    }

    /// Whether the mail may have arrived all the same: the SMTP server
    /// was written the whole message and its answer never came, or a
    /// provider's request went unanswered after its connection was made.
    /// Sending it again may then deliver it twice.
    #[must_use]
    pub fn perhaps_sent(&self) -> bool {
        match &self.cause {
            Cause::None | Cause::Own(_) => false,
            Cause::Engine(error) => error.perhaps_delivered(),
            Cause::Providers(refusals) => refusals.iter().any(vendors::Error::perhaps_taken),
        }
    }

    /// The error as a queue's handler or a workflow's step answers it:
    /// tried again after the wait a provider asked for, or after the wait
    /// of whatever tries the work, where it is
    /// [`transient`](Self::transient), and never otherwise.
    ///
    /// A mail that [may have arrived](Self::perhaps_sent) is tried again
    /// too, so it may arrive twice: the lesser harm for a notice, whose
    /// link is the same link.
    #[must_use]
    pub fn failure(&self) -> Failure {
        if !self.transient() {
            return Failure::never(self);
        }
        match self.retry_after() {
            Some(wait) => Failure::after(self, wait),
            None => Failure::again(self),
        }
    }
}

/// The kind's sentence, the notice it is about, and what
/// `lunarlight-mail` said: its own sentence, or each provider's in turn.
impl fmt::Display for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.kind, f)?;
        if let Some(notice) = self.notice {
            write!(f, " ({notice})")?;
        }
        match &self.cause {
            Cause::None | Cause::Own(_) => Ok(()),
            Cause::Engine(error) => write!(f, ": {error}"),
            Cause::Providers(refusals) => refusals
                .iter()
                .try_for_each(|refused| write!(f, "; {refused}")),
        }
    }
}

/// The kind and the sentence, and nothing a provider said: what it holds
/// below keeps an excerpt of a provider's words, which may name a person.
impl fmt::Debug for MailError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MailError")
            .field("kind", &self.kind())
            .field("said", &self.to_string())
            .finish()
    }
}

impl std::error::Error for MailError {}

#[cfg(test)]
mod tests;

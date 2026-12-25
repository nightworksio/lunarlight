//! The notices of an application's sign-in, written from its own wording
//! and sent as mail.
//!
//! `lunarlight-moth-auth` hands each thing a person is sent to its
//! `Sender`: a link that verifies an address or resets a password as a
//! token, word that an address is taken as nothing but the address, and
//! a link that signs a person in as a mail written already. This is that
//! port over a [`Mailer`]: the application says once what each notice
//! says, and none is left to say as a notice arrives.

use std::fmt;
use std::sync::Arc;

use lunarlight_clock::Clock;
use lunarlight_http::{Base, Plain};
use lunarlight_moth_auth::{Notice, Sender, Unsent};
use lunarlight_rand::Random;
use lunarlight_secret::Secret;

use crate::error::{MailError, MailErrorKind};
use crate::mail::Mail;
use crate::mailer::Mailer;
use crate::template::Template;
use crate::transport::{Carried, Transport};

/// The parameter of a callback's address that carries a notice's token.
pub const TOKEN_PARAMETER: &str = "token";

/// The kind of the notice whose link verifies an address.
const VERIFY: &str = "verify";

/// The kind of the notice whose link sets a new password.
const RESET: &str = "reset";

/// The kind of the notice that tells an address's holder it is taken.
const TAKEN: &str = "taken";

/// A wording that carries a link, and the address of the application's
/// own route the link leads to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Linked {
    callback: String,
    query: bool,
    template: Template,
}

impl Linked {
    /// `template`, its link addressed at `callback`.
    fn new(callback: &str, template: Template) -> Result<Self, MailError> {
        if Base::endpoint(callback, Plain::Loopback).is_err() {
            return Err(MailError::new(MailErrorKind::BadCallback));
        }
        if !template.links() {
            return Err(MailError::new(MailErrorKind::Unmarked));
        }
        Ok(Self {
            callback: callback.to_owned(),
            query: callback.contains('?'),
            template,
        })
    }

    /// The mail to `to` whose link carries `token`: the callback, with
    /// the token as its parameter [`TOKEN_PARAMETER`].
    fn mail(&self, to: &str, token: &str) -> Result<Mail, MailError> {
        let joint = if self.query { '&' } else { '?' };
        let mut link = self.callback.clone();
        link.push(joint);
        link.push_str(TOKEN_PARAMETER);
        link.push('=');
        link.push_str(token);
        self.template.linked(to, &Secret::new(link))
    }
}

/// What each notice of a password's work says, in the application's
/// words: the mail that verifies an address, the one that resets a
/// password, and the one that tells an address's holder that somebody
/// asked for an account by it.
///
/// A link's wording is given with the address of the application's own
/// route that takes its token, of `https`, or of `http` at this machine:
/// the link is that address with the token as its parameter
/// [`TOKEN_PARAMETER`], written where [`LINK_MARK`](crate::LINK_MARK)
/// stands, and escaped in the HTML part.
///
/// ```
/// use lunarlight_moth_mail::{Template, Wording};
///
/// let verify = Template::new("Verify your address", "Open {link} to verify it.")
///     .html("<p><a href=\"{link}\">Verify your address</a></p>");
/// let reset = Template::new("Set a new password", "Open {link} to set one.");
/// let taken = Template::new("Somebody asked", "An account was asked for by your address.");
///
/// let wording = Wording::new()
///     .verify("https://notes.example/verify", verify)?
///     .reset("https://notes.example/reset", reset)?
///     .taken(taken)?;
/// assert_ne!(wording, Wording::new());
/// # Ok::<(), lunarlight_moth_mail::MailError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wording {
    verify: Option<Linked>,
    reset: Option<Linked>,
    taken: Option<Template>,
}

impl Wording {
    /// No wording yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, the link that verifies an address worded as `template`
    /// and addressed at `callback`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::BadCallback`] where `callback` is no address of
    /// `https`, or of `http` at this machine, or holds a login or a
    /// fragment; and [`MailErrorKind::Unmarked`] where a part of
    /// `template` has no place for the link.
    pub fn verify(self, callback: &str, template: Template) -> Result<Self, MailError> {
        Ok(Self {
            verify: Some(Linked::new(callback, template)?),
            ..self
        })
    }

    /// The same, the link that sets a new password worded as `template`
    /// and addressed at `callback`.
    ///
    /// # Errors
    ///
    /// As [`verify`](Self::verify) says.
    pub fn reset(self, callback: &str, template: Template) -> Result<Self, MailError> {
        Ok(Self {
            reset: Some(Linked::new(callback, template)?),
            ..self
        })
    }

    /// The same, the mail that tells the holder of an address that
    /// somebody asked for an account by it worded as `template`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Marked`] where a part of `template` has a place
    /// for a link: this mail carries none.
    pub fn taken(self, template: Template) -> Result<Self, MailError> {
        if !template.plain() {
            return Err(MailError::new(MailErrorKind::Marked));
        }
        Ok(Self {
            taken: Some(template),
            ..self
        })
    }
}

/// A [`Wording`] that says every notice.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Worded {
    verify: Linked,
    reset: Linked,
    taken: Template,
}

impl Worded {
    /// The mail to `to` of the notice of `kind` that carries `token`.
    fn linked(&self, kind: &'static str, to: &str, token: &str) -> Result<Mail, MailError> {
        match kind {
            VERIFY => self.verify.mail(to, token),
            RESET => self.reset.mail(to, token),
            _ => Err(MailError::unworded(kind)),
        }
    }

    /// The mail to `to` of the notice of `kind` that carries nothing.
    fn plain(&self, kind: &'static str, to: &str) -> Result<Mail, MailError> {
        if kind != TAKEN {
            return Err(MailError::unworded(kind));
        }
        self.taken.mail(to)
    }
}

/// What a notifier tells of a notice that was not sent: the notice's kind
/// and why, and never its address or its link.
type Told = dyn Fn(&'static str, &MailError) + Send + Sync;

/// A [`Mailer`] that sends the notices of `lunarlight-moth-auth`: its
/// `Sender`, which an application hands `Passwords` and `MagicLinks`.
///
/// A notice that is handed over written, a sign-in link's, is sent as it
/// is: the application worded it where it set its links up. Every other
/// is written from the [`Wording`] the notifier was made with.
///
/// The port answers `Unsent` for any failure, which holds nothing, as a
/// failure may be about an address. Why is told to what
/// [`telling`](Self::telling) names, or read from
/// [`notify`](Self::notify), in an error that repeats neither the address
/// nor the link.
///
/// A notice goes out only where its address has an account, so a sender
/// that takes long to answer says by its time what the answer does not.
/// An application that would not have it said hands the notice to a
/// queue, and sends it here from the queue's consumer.
pub struct Notifier<T, C, R> {
    mailer: Mailer<T, C, R>,
    worded: Option<Worded>,
    told: Option<Arc<Told>>,
}

impl<T, C, R> fmt::Debug for Notifier<T, C, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Notifier")
            .field("mailer", &self.mailer)
            .field("worded", &self.worded.is_some())
            .field("told", &self.told.is_some())
            .finish()
    }
}

impl<T, C, R> Mailer<T, C, R> {
    /// The mailer as what sends every notice, each worded as `wording`
    /// says.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where `wording` leaves a notice out,
    /// with the [notice](MailError::notice) it leaves out: `verify`,
    /// `reset` or `taken`. A notice with no wording is refused here, as
    /// the application starts, and never as it is sent.
    pub fn notifying(self, wording: Wording) -> Result<Notifier<T, C, R>, MailError> {
        let Wording {
            verify,
            reset,
            taken,
        } = wording;
        let worded = Worded {
            verify: verify.ok_or(MailError::unworded(VERIFY))?,
            reset: reset.ok_or(MailError::unworded(RESET))?,
            taken: taken.ok_or(MailError::unworded(TAKEN))?,
        };
        Ok(Notifier {
            mailer: self,
            worded: Some(worded),
            told: None,
        })
    }

    /// The mailer as what sends the links that sign a person in, and no
    /// other notice: for an application that signs in by links alone,
    /// whose mail is worded where its links are set up. A notice of
    /// another kind is refused as [`MailErrorKind::Unworded`].
    #[must_use]
    pub fn lettering(self) -> Notifier<T, C, R> {
        Notifier {
            mailer: self,
            worded: None,
            told: None,
        }
    }
}

impl<T, C, R> Notifier<T, C, R> {
    /// The same, telling `tell` of each notice the port could not send:
    /// the notice's kind, and why. What it is handed names no address and
    /// no link, so it is written to a log as it is.
    #[must_use]
    pub fn telling(self, tell: impl Fn(&'static str, &MailError) + Send + Sync + 'static) -> Self {
        Self {
            told: Some(Arc::new(tell)),
            ..self
        }
    }

    /// The mailer it sends through, for the mail an application composes
    /// itself.
    #[must_use]
    pub const fn mailer(&self) -> &Mailer<T, C, R> {
        &self.mailer
    }

    /// `notice` as the mail it is sent as.
    fn mail(&self, notice: &Notice) -> Result<Mail, MailError> {
        let (kind, to) = (notice.kind(), notice.address());
        if let Some(letter) = notice.letter() {
            let mail = Mail::new(to, letter.subject(), letter.text().expose())?;
            return Ok(match letter.html() {
                Some(html) => mail.html(html.expose()),
                None => mail,
            });
        }
        let Some(worded) = &self.worded else {
            return Err(MailError::unworded(kind));
        };
        match notice.token() {
            Some(token) => worded.linked(kind, to, token.expose()),
            None => worded.plain(kind, to),
        }
    }
}

impl<T: Transport, C: Clock, R: Random> Notifier<T, C, R> {
    /// `notice`, written and sent to its address.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where the notifier has no wording for
    /// a notice of its kind; [`MailErrorKind::BadMail`] where its address
    /// is none a mail is sent to; and as [`Mailer::send`] says.
    pub async fn notify(&self, notice: Notice) -> Result<Carried, MailError> {
        let mail = self.mail(&notice)?;
        self.mailer.send(mail).await
    }
}

impl<T: Transport, C: Clock, R: Random> Sender for Notifier<T, C, R> {
    async fn send(&self, notice: Notice) -> Result<(), Unsent> {
        let kind = notice.kind();
        match self.notify(notice).await {
            Ok(_) => Ok(()),
            Err(error) => {
                if let Some(tell) = &self.told {
                    tell(kind, &error);
                }
                Err(Unsent)
            }
        }
    }
}

#[cfg(test)]
mod tests;

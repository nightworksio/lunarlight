//! What the notices of a password's work say, in an application's own words:
//! the mail that verifies an address, the one that resets a password, and
//! the one that says an address is taken, each written from a template that
//! was judged as the application started.

use lunarlight_http::{Base, Plain};
use lunarlight_secret::Secret;

use crate::error::{MailError, MailErrorKind};
use crate::mail::Mail;
use crate::template::Template;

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
/// use lunarlight_mailer::{Template, Wording};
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
/// # Ok::<(), lunarlight_mailer::MailError>(())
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

    /// The same as what every notice is written from.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where a notice is left out, with the
    /// [notice](MailError::notice) it is: `verify`, `reset` or `taken`. A
    /// notice with no wording is refused here, as the application starts,
    /// and never as it is sent.
    pub fn whole(self) -> Result<Worded, MailError> {
        let Self {
            verify,
            reset,
            taken,
        } = self;
        Ok(Worded {
            verify: verify.ok_or(MailError::unworded(VERIFY))?,
            reset: reset.ok_or(MailError::unworded(RESET))?,
            taken: taken.ok_or(MailError::unworded(TAKEN))?,
        })
    }
}

/// A [`Wording`] that says every notice, as [`Wording::whole`] answers it:
/// what a sender of an application's notices writes each mail from.
///
/// It is asked by a notice's word, `verify`, `reset` or `taken`, which is
/// the name a sign-in calls it by, so that one it has no wording for is
/// refused by that name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worded {
    verify: Linked,
    reset: Linked,
    taken: Template,
}

impl Worded {
    /// The mail to `to` of the notice `kind`, `verify` or `reset`, whose
    /// link is its callback with `token` as the parameter
    /// [`TOKEN_PARAMETER`].
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where `kind` is no notice with a link,
    /// and [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn linked(&self, kind: &'static str, to: &str, token: &str) -> Result<Mail, MailError> {
        match kind {
            VERIFY => self.verify.mail(to, token),
            RESET => self.reset.mail(to, token),
            _ => Err(MailError::unworded(kind)),
        }
    }

    /// The mail to `to` of the notice `kind`, `taken`, which carries no
    /// link.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where `kind` is any other, and
    /// [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn plain(&self, kind: &'static str, to: &str) -> Result<Mail, MailError> {
        if kind != TAKEN {
            return Err(MailError::unworded(kind));
        }
        self.taken.mail(to)
    }
}

#[cfg(test)]
mod tests;

//! The notices of an application's sign-in, written from its own wording
//! and sent as mail.
//!
//! `lunarlight-signin` hands each thing a person is sent to its
//! `Notices`: a link that verifies an address or resets a password as a
//! token, word that an address is taken or that an account was changed as
//! nothing but the address, a new access key with its name, and a link that
//! signs a person in as a mail written already. This is that
//! port over a [`Mailer`]: the application says once what each notice
//! says, and none is left to say as a notice arrives.

use std::fmt;
use std::sync::Arc;

use lunarlight_clock::Clock;
use lunarlight_locale::{Tag, fallbacks};
use lunarlight_mailer::{Carried, Mail, MailError, Mailer, Transport, Worded, Wording};
use lunarlight_rand::Random;
use lunarlight_signin::{Notice, Notices, NoticesError};

/// What a notifier tells of a notice that was not sent: the notice's kind
/// and why, and never its address or its link.
type Told = dyn Fn(&'static str, &MailError) + Send + Sync;

/// A [`Mailer`] that sends the notices of `lunarlight-signin`: its
/// `Notices`, which an application makes the `Outbox` of its `Passwords` and
/// `MagicLinks` over.
///
/// A notice that is handed over written, a sign-in link's, is sent as it
/// is: the application worded it where it set its links up. Every other
/// is written from the [`Wording`] the notifier was made with, or from the one
/// it has [`also`](Self::also) in the language of the notice.
///
/// The port answers `NoticesError` for any failure, which holds nothing, as a
/// failure may be about an address. Why is told to what
/// [`telling`](Self::telling) names, or read from
/// [`notify`](Self::notify), in an error that repeats neither the address
/// nor the link.
///
/// It takes as long as a mail does, and no answer waits for it: `signin`
/// sends a notice through its `Outbox` alone, once whoever asked was
/// answered.
pub struct Notifier<T, C, R> {
    mailer: Mailer<T, C, R>,
    worded: Option<Worded>,
    /// The wording in each other language, by its canonical tag.
    others: Vec<(Tag, Worded)>,
    told: Option<Arc<Told>>,
}

impl<T, C, R> fmt::Debug for Notifier<T, C, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Notifier")
            .field("mailer", &self.mailer)
            .field("worded", &self.worded.is_some())
            .field("others", &self.others.len())
            .field("told", &self.told.is_some())
            .finish()
    }
}

impl<T, C, R> Notifier<T, C, R> {
    /// What sends every notice through `mailer`, each worded as `wording`
    /// says.
    ///
    /// # Errors
    ///
    /// A [`MailError`] of the kind `unworded` where `wording` leaves a
    /// notice out, with the [notice](MailError::notice) it leaves out, such
    /// as `verify` or `factor_off`, and does not say that the application
    /// has none of its kind. A notice with no wording is refused
    /// here, as the application starts, and never as it is sent.
    pub fn new(mailer: Mailer<T, C, R>, wording: Wording) -> Result<Self, MailError> {
        Ok(Self {
            mailer,
            worded: Some(wording.whole()?),
            others: Vec::new(),
            told: None,
        })
    }

    /// What sends the links that sign a person in through `mailer`, and no
    /// other notice: for an application that signs in by links alone,
    /// whose mail is worded where its links are set up. A notice of
    /// another kind is refused as `unworded`, so one that has a second
    /// factor or access keys words those with [`new`](Self::new), and says
    /// that it is [`without_passwords`](Wording::without_passwords).
    #[must_use]
    pub fn lettering(mailer: Mailer<T, C, R>) -> Self {
        Self {
            mailer,
            worded: None,
            others: Vec::new(),
            told: None,
        }
    }

    /// The same, each notice to a reader of `language` worded as `wording`
    /// says, in place of any it had for them before.
    ///
    /// A notice is worded in its [`Notice::language`], or in what is left of
    /// it as subtags are dropped: one in `nl-BE` as `nl` is. In any other, and
    /// where it has none, it is worded as the notifier was made with. A
    /// sign-in link's is worded in another language where the links are set
    /// up, by `MagicLinks::also`.
    ///
    /// # Errors
    ///
    /// As [`new`](Self::new) says: each language words every notice, so that
    /// none is sent in another for want of one.
    pub fn also(mut self, language: &Tag, wording: Wording) -> Result<Self, MailError> {
        let (language, worded) = (language.canonical(), wording.whole()?);
        self.others.retain(|(tag, _)| *tag != language);
        self.others.push((language, worded));
        Ok(self)
    }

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

    /// What says a notice to a reader of `language`.
    fn worded(&self, language: Option<&Tag>) -> Option<&Worded> {
        let wanted: Vec<Tag> = language.map(Tag::canonical).into_iter().collect();
        let near = fallbacks(&wanted);
        near.iter()
            .find_map(|tag| self.others.iter().find(|(other, _)| other == tag))
            .map_or(self.worded.as_ref(), |(_, worded)| Some(worded))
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
        let Some(worded) = self.worded(notice.language()) else {
            return Err(MailError::unworded(kind));
        };
        match (notice.token(), notice.about()) {
            (Some(token), _) => worded.linked(kind, to, token.expose()),
            (None, Some(name)) => worded.named(kind, to, name),
            (None, None) => worded.plain(kind, to),
        }
    }
}

impl<T: Transport, C: Clock, R: Random> Notifier<T, C, R> {
    /// `notice`, written and sent to its address.
    ///
    /// # Errors
    ///
    /// A [`MailError`] of the kind `unworded` where the notifier has no
    /// wording for a notice of its kind; `bad_mail` where its address is
    /// none a mail is sent to; and as [`Mailer::send`] says.
    pub async fn notify(&self, notice: Notice) -> Result<Carried, MailError> {
        let mail = self.mail(&notice)?;
        self.mailer.send(mail).await
    }
}

impl<T: Transport, C: Clock, R: Random> Notices for Notifier<T, C, R> {
    async fn send(&self, notice: Notice) -> Result<(), NoticesError> {
        let kind = notice.kind();
        match self.notify(notice).await {
            Ok(_) => Ok(()),
            Err(error) => {
                if let Some(tell) = &self.told {
                    tell(kind, &error);
                }
                Err(NoticesError)
            }
        }
    }
}

#[cfg(test)]
mod tests;

//! What the notices of a sign-in say, in an application's own words: the
//! mail that verifies an address, the one that resets a password, and those
//! that tell a person what was changed of their account, each written from a
//! template that was judged as the application started.

use std::collections::{BTreeMap, BTreeSet};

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

/// The kind of the notice that a password was changed or reset.
const PASSWORD_CHANGED: &str = "password_changed";

/// The kind of the notice that a passkey was registered.
const PASSKEY: &str = "passkey";

/// The kind of the notice that a second factor was turned on.
const FACTOR_ON: &str = "factor_on";

/// The kind of the notice that a second factor was turned off.
const FACTOR_OFF: &str = "factor_off";

/// The kind of the notice that an authenticator app was turned off, as too
/// many of its codes were wrong.
const APP_OFF: &str = "app_off";

/// The kind of the notice that new recovery codes were made.
const RECOVERY_CODES: &str = "recovery_codes";

/// The kind of the notice that a recovery code signed somebody in.
const RECOVERY_USED: &str = "recovery_used";

/// The kind of the notice that an access key was made.
const ACCESS_KEY: &str = "access_key";

/// The notices of a password's work.
const PASSWORDS: [&str; 4] = [VERIFY, RESET, TAKEN, PASSWORD_CHANGED];

/// The notices of passkeys.
const PASSKEYS: [&str; 1] = [PASSKEY];

/// The notices of a second factor.
const SECOND_FACTOR: [&str; 5] = [
    FACTOR_ON,
    FACTOR_OFF,
    APP_OFF,
    RECOVERY_CODES,
    RECOVERY_USED,
];

/// The notices of access keys.
const ACCESS_KEYS: [&str; 1] = [ACCESS_KEY];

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

/// How one notice is worded.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Words {
    /// With a link.
    Linked(Linked),
    /// As it is written.
    Plain(Template),
    /// With the name of the thing it is about.
    Named(Template),
}

/// What each notice of a sign-in says, in the application's words: of a
/// password's work, the mail that verifies an address, the one that resets
/// a password, and the one that tells an address's holder that somebody
/// asked for an account by it; and what tells a person that their password
/// or their second factor was changed, their recovery code used, or a
/// passkey or an access key made for them.
///
/// The last are for whoever did not do it, who learns of it by nothing
/// else. So a wording that says nothing of them is not whole: an
/// application that has none of a kind says so, with
/// [`without_passwords`](Self::without_passwords),
/// [`without_passkeys`](Self::without_passkeys),
/// [`without_second_factor`](Self::without_second_factor) and
/// [`without_access_keys`](Self::without_access_keys).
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
/// let changed = Template::new("Your password was changed", "Was it you?");
/// let key = Template::new("A new access key", "The key \"{name}\" was made. Was it you?");
///
/// let wording = Wording::new()
///     .verify("https://notes.example/verify", verify)?
///     .reset("https://notes.example/reset", reset)?
///     .taken(taken)?
///     .password_changed(changed)?
///     .access_key(key)?
///     .without_passkeys()
///     .without_second_factor();
/// assert!(wording.whole().is_ok());
/// # Ok::<(), lunarlight_mailer::MailError>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Wording {
    words: BTreeMap<&'static str, Words>,
    /// The notices the application says it has none of.
    without: BTreeSet<&'static str>,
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
        let linked = Linked::new(callback, template)?;
        Ok(self.saying(VERIFY, Words::Linked(linked)))
    }

    /// The same, the link that sets a new password worded as `template`
    /// and addressed at `callback`.
    ///
    /// # Errors
    ///
    /// As [`verify`](Self::verify) says.
    pub fn reset(self, callback: &str, template: Template) -> Result<Self, MailError> {
        let linked = Linked::new(callback, template)?;
        Ok(self.saying(RESET, Words::Linked(linked)))
    }

    /// The same, the mail that tells the holder of an address that
    /// somebody asked for an account by it worded as `template`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Marked`] where a part of `template` has a place
    /// for a link: this mail carries none.
    pub fn taken(self, template: Template) -> Result<Self, MailError> {
        self.plain(TAKEN, template)
    }

    /// The same, the mail that tells a person that their password was
    /// changed or reset worded as `template`.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn password_changed(self, template: Template) -> Result<Self, MailError> {
        self.plain(PASSWORD_CHANGED, template)
    }

    /// The same, the mail that tells a person that a passkey signs in to
    /// their account from here on worded as `template`.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn passkey(self, template: Template) -> Result<Self, MailError> {
        self.plain(PASSKEY, template)
    }

    /// The same, the mail that tells a person that an authenticator app
    /// was made their second factor worded as `template`.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn factor_on(self, template: Template) -> Result<Self, MailError> {
        self.plain(FACTOR_ON, template)
    }

    /// The same, the mail that tells a person that their second factor
    /// was turned off worded as `template`.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn factor_off(self, template: Template) -> Result<Self, MailError> {
        self.plain(FACTOR_OFF, template)
    }

    /// The same, the mail that tells a person that their authenticator app
    /// was turned off, as a hundred of its codes in a row were wrong, worded
    /// as `template`.
    ///
    /// Whoever tried them had proved the first factor. So it says that the
    /// password should be changed, where the person has one, and that a
    /// recovery code signs in and turns the app on again.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn app_off(self, template: Template) -> Result<Self, MailError> {
        self.plain(APP_OFF, template)
    }

    /// The same, the mail that tells a person that new recovery codes
    /// were made, in place of those they had, worded as `template`.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn recovery_codes(self, template: Template) -> Result<Self, MailError> {
        self.plain(RECOVERY_CODES, template)
    }

    /// The same, the mail that tells a person that a recovery code of
    /// theirs signed somebody in worded as `template`.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn recovery_used(self, template: Template) -> Result<Self, MailError> {
        self.plain(RECOVERY_USED, template)
    }

    /// The same, the mail that tells a person that an access key was made
    /// for their account worded as `template`: the key's name is written
    /// where [`NAME_MARK`](crate::NAME_MARK) stands, escaped in the HTML
    /// part.
    ///
    /// # Errors
    ///
    /// As [`taken`](Self::taken) says.
    pub fn access_key(self, template: Template) -> Result<Self, MailError> {
        let template = unlinked(template)?;
        Ok(self.saying(ACCESS_KEY, Words::Named(template)))
    }

    /// The same, for an application where nobody has a password, which
    /// sends none of `verify`, `reset`, `taken` and `password_changed`.
    #[must_use]
    pub fn without_passwords(self) -> Self {
        self.lacking(&PASSWORDS)
    }

    /// The same, for an application where nobody has a passkey.
    #[must_use]
    pub fn without_passkeys(self) -> Self {
        self.lacking(&PASSKEYS)
    }

    /// The same, for an application where nobody has a second factor.
    #[must_use]
    pub fn without_second_factor(self) -> Self {
        self.lacking(&SECOND_FACTOR)
    }

    /// The same, for an application where nobody makes access keys.
    #[must_use]
    pub fn without_access_keys(self) -> Self {
        self.lacking(&ACCESS_KEYS)
    }

    /// The same as what every notice is written from.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where a notice has no words and the
    /// application did not say that it has none of its kind, with the
    /// [notice](MailError::notice) it is, such as `verify` or `factor_off`.
    /// A notice with no wording is refused here, as the application starts,
    /// and never as it is sent.
    pub fn whole(self) -> Result<Worded, MailError> {
        let first = PASSWORDS.iter().chain(&PASSKEYS);
        let kinds = first.chain(&SECOND_FACTOR).chain(&ACCESS_KEYS);
        for kind in kinds.copied() {
            if !self.words.contains_key(kind) && !self.without.contains(kind) {
                return Err(MailError::unworded(kind));
            }
        }
        Ok(Worded(self.words))
    }

    /// The same, the notice `kind` worded as `words`.
    fn saying(mut self, kind: &'static str, words: Words) -> Self {
        self.words.insert(kind, words);
        self
    }

    /// The same, the notice `kind`, which carries no link, worded as
    /// `template`.
    fn plain(self, kind: &'static str, template: Template) -> Result<Self, MailError> {
        let template = unlinked(template)?;
        Ok(self.saying(kind, Words::Plain(template)))
    }

    /// The same, for an application that has none of `kinds`.
    fn lacking(mut self, kinds: &[&'static str]) -> Self {
        self.without.extend(kinds);
        self
    }
}

/// `template`, where it has no place for a link.
fn unlinked(template: Template) -> Result<Template, MailError> {
    if template.plain() {
        Ok(template)
    } else {
        Err(MailError::new(MailErrorKind::Marked))
    }
}

/// A [`Wording`] that says every notice its application sends, as
/// [`Wording::whole`] answers it: what a sender of an application's notices
/// writes each mail from.
///
/// It is asked by a notice's word, such as `verify` or `factor_off`, which
/// is the name a sign-in calls it by, so that one it has no wording for is
/// refused by that name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worded(BTreeMap<&'static str, Words>);

impl Worded {
    /// The mail to `to` of the notice `kind`, `verify` or `reset`, whose
    /// link is its callback with `token` as the parameter
    /// [`TOKEN_PARAMETER`].
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where no notice `kind` with a link is
    /// worded, and [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn linked(&self, kind: &'static str, to: &str, token: &str) -> Result<Mail, MailError> {
        match self.0.get(kind) {
            Some(Words::Linked(linked)) => linked.mail(to, token),
            _ => Err(MailError::unworded(kind)),
        }
    }

    /// The mail to `to` of the notice `kind`, which carries nothing but its
    /// words, such as `taken`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where no such notice is worded, and
    /// [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn plain(&self, kind: &'static str, to: &str) -> Result<Mail, MailError> {
        match self.0.get(kind) {
            Some(Words::Plain(template)) => template.mail(to),
            _ => Err(MailError::unworded(kind)),
        }
    }

    /// The mail to `to` of the notice `kind`, `access_key`, which is about
    /// what the person called `name`.
    ///
    /// # Errors
    ///
    /// [`MailErrorKind::Unworded`] where no such notice is worded, and
    /// [`MailErrorKind::BadMail`] where `to` is no mailbox.
    pub fn named(&self, kind: &'static str, to: &str, name: &str) -> Result<Mail, MailError> {
        match self.0.get(kind) {
            Some(Words::Named(template)) => template.named(to, name),
            _ => Err(MailError::unworded(kind)),
        }
    }
}

#[cfg(test)]
mod tests;

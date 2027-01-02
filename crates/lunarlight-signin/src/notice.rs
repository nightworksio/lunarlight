//! What a person who signs in is sent, and the port it is sent through.
//!
//! A link that resets a password or verifies an address reaches its
//! person by mail, or by whatever else the application sends with. What
//! is sent, in which words and through which service, is the
//! application's: it is handed a [`Notice`], and writes the token into
//! the link itself.
//!
//! What was changed of what an account is proven by, its password, a
//! passkey, its second factor or an access key, is told as well, to an
//! address the application knew before: whoever did not do it learns of it
//! there (NIST SP 800-63B, section 4.6).
//!
//! A link that signs a person in is handed over written: the mail the
//! application worded for it, the link in its text and escaped in its
//! HTML part.

use std::fmt;
use std::time::Duration;

use lunarlight_locale::Tag;
use lunarlight_token::Token;

use crate::contacts::Contact;
use crate::magic::Letter;

/// What a person is sent, at which address and in which language.
///
/// A token in it is a [`Token`], which never prints: it leaves through
/// `expose`, where the application writes it into the link. So the
/// `Debug` of a notice, which is written by hand over the token's own,
/// shows its address and its token redacted, and a mail that holds a link
/// as a [`Letter`] shows itself: by its subject alone.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Notice {
    /// The link that verifies the address: an account was just made for
    /// it, or its holder asked for the link again.
    Verify {
        /// The address the account signs in by, and its person's language.
        to: Contact,
        /// The token [`Passwords::verify`](crate::Passwords::verify)
        /// takes, beside the account's password.
        token: Token,
        /// How long the token lasts from when it was made.
        lasts: Duration,
    },
    /// The link that sets a new password, which somebody asked for by
    /// the address.
    Reset {
        /// The address the account signs in by, and its person's language.
        to: Contact,
        /// The token [`Passwords::reset`](crate::Passwords::reset) takes.
        token: Token,
        /// How long the token lasts from when it was made.
        lasts: Duration,
    },
    /// Somebody asked for an account by an address that signs in to one
    /// already: its holder is told, and whoever asked is told nothing.
    Taken {
        /// The address the account signs in by, and its person's language.
        to: Contact,
    },
    /// The link that signs its holder in, which somebody asked for by
    /// the address: the mail of [`MagicLinks`](crate::MagicLinks), written.
    SignIn {
        /// The address the link was asked for by, and the language of the
        /// request that asked.
        to: Contact,
        /// The mail, the link written into each part of it: boxed, so
        /// that a notice of any kind is as small as one that holds a
        /// token.
        letter: Box<Letter>,
        /// How long the link lasts from when it was made.
        lasts: Duration,
    },
    /// The account's password was changed, by whoever knew it or through a
    /// reset's link, and its other sessions ended.
    PasswordChanged {
        /// The address the account signs in by, and its person's language.
        to: Contact,
    },
    /// A passkey signs in to the account from here on.
    Passkey {
        /// Where the application reaches the person, and in which language.
        to: Contact,
    },
    /// An authenticator app is the account's second factor from here on, or
    /// is in place of another.
    FactorOn {
        /// Where the application reaches the person, and in which language.
        to: Contact,
    },
    /// The account has no second factor any more, nor recovery codes.
    FactorOff {
        /// Where the application reaches the person, and in which language.
        to: Contact,
    },
    /// The account's authenticator app was turned off, as
    /// [`MOST_WRONG`](crate::MOST_WRONG) of its codes in a row were wrong, and
    /// a recovery code alone confirms a sign-in until one held.
    ///
    /// Whoever tried them had proved the first factor. So the mail says that
    /// the password should be changed, where the account has one, which ends
    /// what they had begun as well.
    AppOff {
        /// Where the application reaches the person, and in which language.
        to: Contact,
    },
    /// New recovery codes were made, and those before them open nothing.
    RecoveryCodes {
        /// Where the application reaches the person, and in which language.
        to: Contact,
    },
    /// A recovery code signed somebody in, in place of the app.
    RecoveryUsed {
        /// Where the application reaches the person, and in which language.
        to: Contact,
    },
    /// An access key was made for the account.
    AccessKey {
        /// Where the application reaches the person, and in which language.
        to: Contact,
        /// What the person called it, which is the person's own text: an
        /// application that writes it into HTML escapes it.
        name: String,
    },
}

impl Notice {
    /// Whom it is for: their address, and the language it is worded in.
    #[must_use]
    pub const fn to(&self) -> &Contact {
        match self {
            Self::Verify { to, .. }
            | Self::Reset { to, .. }
            | Self::Taken { to }
            | Self::SignIn { to, .. }
            | Self::PasswordChanged { to }
            | Self::Passkey { to }
            | Self::FactorOn { to }
            | Self::FactorOff { to }
            | Self::AppOff { to }
            | Self::RecoveryCodes { to }
            | Self::RecoveryUsed { to }
            | Self::AccessKey { to, .. } => to,
        }
    }

    /// The same, in `language`, a request's, where its reader's own is not
    /// known and whoever sent the request is expected to read it: they asked
    /// for a link.
    ///
    /// Any other tells its reader what somebody did, who may be an intruder.
    /// They would choose a language its reader does not have for the one mail
    /// that warns of them.
    pub(crate) fn or_in(mut self, language: Option<&Tag>) -> Self {
        if let Self::Verify { to, .. } | Self::Reset { to, .. } | Self::SignIn { to, .. } =
            &mut self
            && to.language.is_none()
        {
            to.language = language.cloned();
        }
        self
    }

    /// The address it is sent to.
    #[must_use]
    pub fn address(&self) -> &str {
        self.to().address()
    }

    /// The language it is worded in, by its tag: the one the application
    /// keeps of whoever it is for. Where it keeps none, a notice of a link is
    /// in the one of the request that asked for the link, and any other names
    /// none, as [`Outbox::read_in`](crate::Outbox::read_in) says.
    #[must_use]
    pub const fn language(&self) -> Option<&Tag> {
        self.to().language()
    }

    /// The token the application writes into its link, where it is
    /// handed one: none for a notice with no link, and none for a link
    /// that is handed over written, in its [`letter`](Self::letter).
    #[must_use]
    pub const fn token(&self) -> Option<&Token> {
        match self {
            Self::Verify { token, .. } | Self::Reset { token, .. } => Some(token),
            _ => None,
        }
    }

    /// The mail it is, where it is handed over written.
    #[must_use]
    pub fn letter(&self) -> Option<&Letter> {
        match self {
            Self::SignIn { letter, .. } => Some(letter.as_ref()),
            _ => None,
        }
    }

    /// What the person called the thing it is about, where it is about one:
    /// an access key.
    #[must_use]
    pub fn about(&self) -> Option<&str> {
        match self {
            Self::AccessKey { name, .. } => Some(name),
            _ => None,
        }
    }

    /// Which notice it is, in `snake_case`: `verify`, `reset`, `taken`,
    /// `sign_in`, `password_changed`, `passkey`, `factor_on`, `factor_off`,
    /// `app_off`, `recovery_codes`, `recovery_used` or `access_key`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Verify { .. } => "verify",
            Self::Reset { .. } => "reset",
            Self::Taken { .. } => "taken",
            Self::SignIn { .. } => "sign_in",
            Self::PasswordChanged { .. } => "password_changed",
            Self::Passkey { .. } => "passkey",
            Self::FactorOn { .. } => "factor_on",
            Self::FactorOff { .. } => "factor_off",
            Self::AppOff { .. } => "app_off",
            Self::RecoveryCodes { .. } => "recovery_codes",
            Self::RecoveryUsed { .. } => "recovery_used",
            Self::AccessKey { .. } => "access_key",
        }
    }
}

/// Which notice it is, its address, its language where it has one and how
/// long its link lasts, and its
/// token as a [`Token`] shows itself, redacted, or its mail as a
/// [`Letter`] does.
impl fmt::Debug for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Notice");
        shown.field("kind", &self.kind());
        shown.field("address", &self.address());
        if let Some(language) = self.language() {
            shown.field("language", &language.as_str());
        }
        match self {
            Self::Verify { token, lasts, .. } | Self::Reset { token, lasts, .. } => {
                shown.field("token", token).field("lasts", lasts);
            }
            Self::SignIn { letter, lasts, .. } => {
                shown.field("letter", letter).field("lasts", lasts);
            }
            Self::AccessKey { name, .. } => {
                shown.field("name", name);
            }
            _ => {}
        }
        shown.finish()
    }
}

/// The notice was not sent: what a [`Notices`] says of any failure of its
/// own, whose reason is its own to log.
///
/// It holds nothing, as what failed may quote an address or a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NoticesError;

impl fmt::Display for NoticesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the notice was not sent")
    }
}

impl std::error::Error for NoticesError {}

impl NoticesError {
    /// Its kind, in `snake_case`: `unsent`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unsent"
    }
}

lunarlight_port::port! {
    /// What sends a person a [`Notice`]: the port the application implements
    /// over its mail.
    ///
    /// It is reached through an [`Outbox`](crate::Outbox) alone, which sends
    /// a notice once whoever asked was answered. So it may take as long as a
    /// mail does, and no answer says by its time whether an address has an
    /// account. Why a notice was not sent is its own to log, as the answer
    /// is the same either way.
    ///
    /// The method returns `impl Future + Send` and is no `async fn`, so that
    /// a host may move the work to another thread.
    pub trait Notices: Sync {
        /// `notice`, sent to its address.
        ///
        /// # Errors
        ///
        /// [`NoticesError`] where it could not be sent.
        fn send(&self, notice: Notice) -> impl Future<Output = Result<(), NoticesError>> + Send => send_boxed;
    }

    /// [`Notices`] as a trait object: every `Notices` is one.
    ///
    /// `Notices` returns a future of a type each implementation names, so
    /// it cannot be a `dyn Notices`. This is the same port with the future
    /// boxed, for an application that chooses what it sends with as it
    /// starts. A `dyn DynNotices` is a [`Notices`] again, and so are a
    /// reference to one, a `Box` of one and an `Arc` of one.
    pub trait DynNotices;
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::FakeRandom;

    use super::*;

    #[test]
    fn a_change_to_an_account_is_told_by_its_kind_to_an_address() {
        let to = || Contact::new("ada@example.test");
        let name = "a script".to_owned();
        let changed = Notice::PasswordChanged { to: to() };
        let notices = [
            (changed, "password_changed", None),
            (Notice::Passkey { to: to() }, "passkey", None),
            (Notice::FactorOn { to: to() }, "factor_on", None),
            (Notice::FactorOff { to: to() }, "factor_off", None),
            (Notice::AppOff { to: to() }, "app_off", None),
            (Notice::RecoveryCodes { to: to() }, "recovery_codes", None),
            (Notice::RecoveryUsed { to: to() }, "recovery_used", None),
            (
                Notice::AccessKey { to: to(), name },
                "access_key",
                Some("a script"),
            ),
        ];
        for (notice, kind, about) in notices {
            assert_eq!(notice.kind(), kind);
            assert_eq!(notice.address(), "ada@example.test");
            assert_eq!(notice.about(), about);
            assert_eq!((notice.token(), notice.letter()), (None, None));
            let named = about.map(|name| format!(", name: {name:?}"));
            let named = named.unwrap_or_default();
            let shown =
                format!("Notice {{ kind: {kind:?}, address: \"ada@example.test\"{named} }}");
            assert_eq!(format!("{notice:?}"), shown);
        }
    }

    #[test]
    fn a_warning_is_never_in_the_language_of_the_request_that_led_to_it() {
        let french: Tag = "fr".parse().unwrap();
        let dutch: Tag = "nl".parse().unwrap();
        let each = |to: &dyn Fn() -> Contact| {
            [
                Notice::Taken { to: to() },
                Notice::PasswordChanged { to: to() },
                Notice::Passkey { to: to() },
                Notice::FactorOn { to: to() },
                Notice::FactorOff { to: to() },
                Notice::AppOff { to: to() },
                Notice::RecoveryCodes { to: to() },
                Notice::RecoveryUsed { to: to() },
                Notice::AccessKey {
                    to: to(),
                    name: "a script".to_owned(),
                },
            ]
        };
        for notice in each(&|| Contact::new("ada@example.test")) {
            let kind = notice.kind();
            assert_eq!(notice.or_in(Some(&french)).language(), None, "{kind}");
        }
        for notice in each(&|| Contact::new("ada@example.test").reads(dutch.clone())) {
            let kind = notice.kind();
            let told = notice.or_in(Some(&french));
            assert_eq!(told.language(), Some(&dutch), "{kind}");
        }
    }

    #[test]
    fn a_link_is_in_its_reader_s_language_before_the_request_s() {
        let tag = |text: &str| -> Tag { text.parse().unwrap() };
        let french = tag("fr");
        let token = || Token::random(&FakeRandom::seeded(4)).unwrap();
        let lasts = Duration::from_mins(1);
        for verifies in [true, false] {
            let linked = |to: Contact| {
                let token = token();
                if verifies {
                    Notice::Verify { to, token, lasts }
                } else {
                    Notice::Reset { to, token, lasts }
                }
            };
            let ada = || Contact::new("ada@example.test");
            let told = linked(ada().reads(tag("nl"))).or_in(Some(&french));
            assert_eq!(told.language(), Some(&tag("nl")));
            let told = linked(ada()).or_in(Some(&french));
            assert_eq!(told.language(), Some(&french));
            // A request that says none takes away none, and gives none.
            assert_eq!(told.clone().or_in(None), told);
            assert_eq!(linked(ada()).or_in(None).language(), None);
        }
        let told = Notice::Taken {
            to: Contact::new("ada@example.test").reads(tag("nl")),
        };
        let shown = "Notice { kind: \"taken\", address: \"ada@example.test\", language: \"nl\" }";
        assert_eq!(format!("{told:?}"), shown);
    }
}

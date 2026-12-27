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

use lunarlight_token::Token;

use crate::magic::Letter;

/// What a person is sent, and at which address.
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
        /// The address the account signs in by.
        address: String,
        /// The token [`Passwords::verify`](crate::Passwords::verify)
        /// takes, beside the account's password.
        token: Token,
        /// How long the token lasts from when it was made.
        lasts: Duration,
    },
    /// The link that sets a new password, which somebody asked for by
    /// the address.
    Reset {
        /// The address the account signs in by.
        address: String,
        /// The token [`Passwords::reset`](crate::Passwords::reset) takes.
        token: Token,
        /// How long the token lasts from when it was made.
        lasts: Duration,
    },
    /// Somebody asked for an account by an address that signs in to one
    /// already: its holder is told, and whoever asked is told nothing.
    Taken {
        /// The address the account signs in by.
        address: String,
    },
    /// The link that signs its holder in, which somebody asked for by
    /// the address: the mail of [`MagicLinks`](crate::MagicLinks), written.
    SignIn {
        /// The address the link was asked for by.
        address: String,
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
        /// The address the account signs in by.
        address: String,
    },
    /// A passkey signs in to the account from here on.
    Passkey {
        /// The address the application knows the person by.
        address: String,
    },
    /// An authenticator app is the account's second factor from here on, or
    /// is in place of another.
    FactorOn {
        /// The address the application knows the person by.
        address: String,
    },
    /// The account has no second factor any more, nor recovery codes.
    FactorOff {
        /// The address the application knows the person by.
        address: String,
    },
    /// The account's authenticator app was turned off, as
    /// [`MOST_WRONG`](crate::MOST_WRONG) of its codes in a row were wrong, and
    /// a recovery code alone confirms a sign-in until one held.
    ///
    /// Whoever tried them had proved the first factor. So the mail says that
    /// the password should be changed, where the account has one, which ends
    /// what they had begun as well.
    AppOff {
        /// The address the application knows the person by.
        address: String,
    },
    /// New recovery codes were made, and those before them open nothing.
    RecoveryCodes {
        /// The address the application knows the person by.
        address: String,
    },
    /// A recovery code signed somebody in, in place of the app.
    RecoveryUsed {
        /// The address the application knows the person by.
        address: String,
    },
    /// An access key was made for the account.
    AccessKey {
        /// The address the application knows the person by.
        address: String,
        /// What the person called it, which is the person's own text: an
        /// application that writes it into HTML escapes it.
        name: String,
    },
}

impl Notice {
    /// The address it is sent to.
    #[must_use]
    pub fn address(&self) -> &str {
        match self {
            Self::Verify { address, .. }
            | Self::Reset { address, .. }
            | Self::Taken { address }
            | Self::SignIn { address, .. }
            | Self::PasswordChanged { address }
            | Self::Passkey { address }
            | Self::FactorOn { address }
            | Self::FactorOff { address }
            | Self::AppOff { address }
            | Self::RecoveryCodes { address }
            | Self::RecoveryUsed { address }
            | Self::AccessKey { address, .. } => address,
        }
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

/// Which notice it is, its address and how long its link lasts, and its
/// token as a [`Token`] shows itself, redacted, or its mail as a
/// [`Letter`] does.
impl fmt::Debug for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Notice");
        shown.field("kind", &self.kind());
        shown.field("address", &self.address());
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
pub struct Unsent;

impl fmt::Display for Unsent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the notice was not sent")
    }
}

impl std::error::Error for Unsent {}

impl Unsent {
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
        /// [`Unsent`] where it could not be sent.
        fn send(&self, notice: Notice) -> impl Future<Output = Result<(), Unsent>> + Send => send_boxed;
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
    use super::*;

    #[test]
    fn a_change_to_an_account_is_told_by_its_kind_to_an_address() {
        let address = || "ada@example.test".to_owned();
        let name = "a script".to_owned();
        let changed = Notice::PasswordChanged { address: address() };
        let notices = [
            (changed, "password_changed", None),
            (Notice::Passkey { address: address() }, "passkey", None),
            (Notice::FactorOn { address: address() }, "factor_on", None),
            (Notice::FactorOff { address: address() }, "factor_off", None),
            (Notice::AppOff { address: address() }, "app_off", None),
            (
                Notice::RecoveryCodes { address: address() },
                "recovery_codes",
                None,
            ),
            (
                Notice::RecoveryUsed { address: address() },
                "recovery_used",
                None,
            ),
            (
                Notice::AccessKey {
                    address: address(),
                    name,
                },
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
}

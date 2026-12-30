//! `Lunarlight\OAuth\Token`, a token a token endpoint gave, and `Held`,
//! the access token kept until shortly before it ends, over the crate's.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{OAuthError, seconds, whole_seconds};
use crate::at::At;
use crate::http::{Response, held};
use crate::secret::Secret;
use crate::thrown::never_made;
use crate::time::{given, told};

/// A token a token endpoint gave (RFC 6749, section 5.1; RFC 8693,
/// section 2.2.1). Every token in it is a `Secret`, named by the member it
/// was read from, and leaves through a method alone, so a token shown
/// anywhere is shown as `[REDACTED:access_token]`.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Token")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Token(pub(super) lunarlight_oauth::Token);

#[php_impl]
impl Token {
    /// Refuses to make one: only `read()` does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The token `response` gives. A success that holds an `error` and no
    /// `access_token` is a refusal, as some services answer one with `200`,
    /// and a member whose value is `null` is read as absent.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `busy` for `429` and `503`; of `refused` for any
    /// other status that is no success, or a success that names an error;
    /// of `too_large` where the body is longer than
    /// `Grant::MOST_ANSWER_BYTES` or was dropped for being so; of
    /// `malformed` where it is not one JSON object, each member once, of
    /// the types RFC 6749 gives them; and of `tokenless` where it holds no
    /// `access_token`, or one that cannot be sent in a header. An `Error`
    /// where the response was not made by the extension, which PHP never
    /// makes of a final class of it.
    pub fn read(response: &Response) -> Result<Self, PhpException> {
        let response = held(response.0.as_ref())?.clone();
        let read = lunarlight_oauth::Token::read(response);
        read.map(Self).map_err(OAuthError::thrown)
    }

    /// The access token.
    pub fn access_token(&self) -> Secret {
        Secret::of_text(self.0.access_token())
    }

    /// The refresh token, where one was given and is not empty.
    pub fn refresh_token(&self) -> Option<Secret> {
        self.0.refresh_token().map(Secret::of_text)
    }

    /// The ID token of `OpenID` Connect, where one was given and is not
    /// empty, as it came: checking its signature and its claims is the
    /// reader of JWTs' work.
    pub fn id_token(&self) -> Option<Secret> {
        self.0.id_token().map(Secret::of_text)
    }

    /// How the access token is sent, as the service names it: `Bearer`
    /// most often, in any case (RFC 6749, section 5.1).
    #[php(getter)]
    pub fn get_token_type(&self) -> Option<String> {
        self.0.token_type().map(str::to_owned)
    }

    /// How many seconds the access token lasts from when it was answered,
    /// where the service said. A negative lifetime is none.
    #[php(getter)]
    pub fn get_expires_in(&self) -> Option<i64> {
        self.0.expires_in().map(whole_seconds)
    }

    /// The scopes the token was given, joined by spaces, where the service
    /// said: it says so where they differ from those asked for.
    #[php(getter)]
    pub fn get_scope(&self) -> Option<String> {
        self.0.scope().map(str::to_owned)
    }

    /// The type of the token a token exchange issued (RFC 8693, section
    /// 2.2.1).
    #[php(getter)]
    pub fn get_issued_token_type(&self) -> Option<String> {
        self.0.issued_token_type().map(str::to_owned)
    }
}

/// The access token the last request gave, held until a margin before it
/// ends, so a request that is slow to arrive, or a clock a little behind
/// the service's, never sends one that has ended. One that lasts no longer
/// than the margin, or whose end was not said, is sent once and not held.
/// It is held in memory alone, and no printing shows it. Several callers may
/// share one: each that finds none asks for one, and the last kept is held.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Held")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Held(lunarlight_oauth::Held);

#[php_impl]
impl Held {
    /// How many seconds before its end a token is no longer sent, by
    /// default.
    const MARGIN: u64 = lunarlight_oauth::Held::MARGIN.as_secs();

    /// The most seconds a token is held, by default, whatever it says it
    /// lasts: an hour, as long as most services let one last.
    const LONGEST: u64 = lunarlight_oauth::Held::LONGEST.as_secs();

    /// Nothing held, letting a token go `margin` seconds before its end,
    /// `MARGIN` where it is left out, and holding one for at most `longest`
    /// seconds from when it is kept, `LONGEST` where it is left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where either is below zero.
    pub fn __construct(margin: Option<i64>, longest: Option<i64>) -> Result<Self, PhpException> {
        let mut made = lunarlight_oauth::Held::new();
        if let Some(margin) = margin {
            made = made.margin(seconds(margin)?);
        }
        if let Some(longest) = longest {
            made = made.longest(seconds(longest)?);
        }
        Ok(Self(made))
    }

    /// The access token it holds at the time `clock` tells, a
    /// `Lunarlight\Clock\Clock` or a PSR-20 clock, or PHP's own where it is
    /// left out, where it holds one still to be sent then.
    ///
    /// # Errors
    ///
    /// A `TypeError` for a clock of another type, and what its `now()`
    /// throws.
    pub fn current(&self, clock: Option<&Zval>) -> Result<Option<Secret>, PhpException> {
        let current = self.0.current(&At(told(clock)?));
        Ok(current.as_ref().map(Secret::of_text))
    }

    /// The access token it holds at `now`, a `DateTimeInterface`, where it
    /// holds one still to be sent then. A token is sent until the instant
    /// it is let go at, and not at that instant.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `now` is no date the engines read.
    pub fn current_at(&self, now: &Zval) -> Result<Option<Secret>, PhpException> {
        let current = self.0.current_at(given(now)?);
        Ok(current.as_ref().map(Secret::of_text))
    }

    /// It, holding `token`'s access token from the time `clock` tells until
    /// its margin before its end; or holding nothing, where it lasts no
    /// longer than the margin or did not say. Whether it is held.
    ///
    /// # Errors
    ///
    /// As `current()`.
    pub fn keep(&self, token: &Token, clock: Option<&Zval>) -> Result<bool, PhpException> {
        Ok(self.0.keep(&token.0, &At(told(clock)?)))
    }

    /// It, holding `token` until `until`, a `DateTimeInterface`, the
    /// instant it is let go at: for a token the caller read itself, whose
    /// margin and longest time it worked out. Neither is taken off, so a
    /// token is held exactly as long as the caller says.
    ///
    /// # Errors
    ///
    /// A `ValueError` where the token is not UTF-8, and a `TypeError` where
    /// `until` is no date the engines read.
    #[php(sensitive(token))]
    pub fn keep_until(&self, token: &Secret, until: &Zval) -> Result<(), PhpException> {
        self.0.keep_until(token.text()?, given(until)?);
        Ok(())
    }

    /// It, holding nothing: for a token the service refused before its
    /// end, which is asked for again.
    pub fn forget(&self) {
        self.0.forget();
    }
}

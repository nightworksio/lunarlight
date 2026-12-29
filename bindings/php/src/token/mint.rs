//! `Lunarlight\Token\Token`, `Mint`, what a token is made for, and `Minted`,
//! one that was made.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;

use super::{Hash, TokenError};
use crate::crypto::drawing_or;
use crate::thrown::never_made;
use crate::time;

/// A token, which opens what it was made for to whoever holds it. It leaves
/// through `expose()` alone, into the link or the cookie it is sent in; its
/// owner keeps its `Hash`.
#[php_class]
#[php(name = "Lunarlight\\Token\\Token")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Token(lunarlight_token::Token);

#[php_impl]
impl Token {
    /// The random bytes of a token `random()` makes.
    const RANDOM_BYTES: i64 = 32;

    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// A token of `Token::RANDOM_BYTES` random bytes and nothing else, in
    /// base64url, drawn from `random`, a `Random\Randomizer`, or from
    /// `random_bytes()` where it is left out: one that carries no claim, such
    /// as an API token, found by its hash.
    ///
    /// # Errors
    ///
    /// A `TokenError` where there were no bytes to draw, and a `TypeError` for
    /// a randomizer of another type.
    pub fn random(random: Option<&Zval>) -> Result<Self, PhpException> {
        let token = drawing_or(random, lunarlight_token::Token::random, TokenError::after);
        token.map(Self)
    }

    /// The token, to write into the link or the cookie it is sent in.
    pub fn expose(&self) -> String {
        self.0.expose().to_owned()
    }

    /// The hash its owner keeps in its place.
    #[php(getter)]
    pub fn get_hash(&self) -> Hash {
        Hash(self.0.hash())
    }
}

/// What a token is made for: a purpose, how long it lasts, and a subject, an
/// issuer and an audience where it carries them. Whoever holds the token can
/// read them, so none of them is a secret.
#[php_class]
#[php(name = "Lunarlight\\Token\\Mint")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Mint {
    purpose: String,
    lasts: i64,
    subject: Option<String>,
    issuer: Option<String>,
    audience: Option<String>,
}

#[php_impl]
impl Mint {
    /// The most seconds a token lasts: 400 days.
    const MOST_LIFE: i64 = 34_560_000;

    /// The most bytes of a subject, an issuer or an audience.
    const MOST_SUBJECT_BYTES: i64 = 128;

    /// A token for `purpose` that lasts `lasts` seconds from when it is made,
    /// about `subject`, made by `issuer` and for `audience` alone, each where
    /// it is given. What a token cannot carry is refused when it is made.
    pub fn __construct(
        purpose: String,
        lasts: i64,
        subject: Option<String>,
        issuer: Option<String>,
        audience: Option<String>,
    ) -> Self {
        Self {
            purpose,
            lasts,
            subject,
            issuer,
            audience,
        }
    }

    /// What it is for.
    #[php(getter)]
    pub fn get_purpose(&self) -> String {
        self.purpose.clone()
    }

    /// How many seconds it lasts.
    #[php(getter)]
    pub fn get_lasts(&self) -> i64 {
        self.lasts
    }

    /// Who or what it is about.
    #[php(getter)]
    pub fn get_subject(&self) -> Option<String> {
        self.subject.clone()
    }

    /// Who makes it.
    #[php(getter)]
    pub fn get_issuer(&self) -> Option<String> {
        self.issuer.clone()
    }

    /// Whom it is for.
    #[php(getter)]
    pub fn get_audience(&self) -> Option<String> {
        self.audience.clone()
    }
}

impl Mint {
    /// What the crate is asked. A token that lasts less than none lasts none,
    /// which the crate refuses as it refuses any it does not make.
    pub(super) fn asked(&self) -> lunarlight_token::Mint<'_> {
        let lasts = Duration::from_secs(u64::try_from(self.lasts).unwrap_or_default());
        let mut asked = lunarlight_token::Mint::new(&self.purpose, lasts);
        if let Some(subject) = &self.subject {
            asked = asked.subject(subject);
        }
        if let Some(issuer) = &self.issuer {
            asked = asked.issuer(issuer);
        }
        if let Some(audience) = &self.audience {
            asked = asked.audience(audience);
        }
        asked
    }
}

/// A token that was made, with what its owner keeps of it.
#[php_class]
#[php(name = "Lunarlight\\Token\\Minted")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Minted(pub(super) lunarlight_token::Minted);

#[php_impl]
impl Minted {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The token, which goes to its holder and is kept by no one else.
    pub fn token(&self) -> Token {
        Token(self.0.token().clone())
    }

    /// What its issuer keeps in its place.
    #[php(getter)]
    pub fn get_hash(&self) -> Hash {
        Hash(*self.0.hash())
    }

    /// When it was issued, to the second.
    #[php(getter)]
    pub fn get_issued(&self) -> Result<Zval, PhpException> {
        time::date(self.0.issued())
    }

    /// When it expires.
    #[php(getter)]
    pub fn get_expires(&self) -> Result<Zval, PhpException> {
        time::date(self.0.expires())
    }
}

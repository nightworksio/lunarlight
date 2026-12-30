//! `Lunarlight\OAuth\Authorization`, the URL a browser is sent to for a
//! code, with its `State` and the challenge of its PKCE `Verifier` (RFC
//! 7636), and the code it comes back with, over the crate's.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::Zval;
use lunarlight_oauth::DRAWN_BYTES;

use super::OAuthError;
use crate::crypto::drawing_or;
use crate::failure;
use crate::secret::Secret;

/// The bytes PHP handed over, as the bytes a verifier or a state writes.
///
/// # Errors
///
/// A `ValueError` where they are not `DRAWN_BYTES` long.
fn drawn_bytes(bytes: BinarySlice<u8>) -> Result<[u8; DRAWN_BYTES], PhpException> {
    let bytes: &[u8] = bytes.into();
    <[u8; DRAWN_BYTES]>::try_from(bytes).or(Err(failure::value_error(
        "a verifier and a state are written from 32 bytes",
    )))
}

/// The proof key a client keeps for one authorization code (RFC 7636): it
/// sends `challenge()` with the browser, and the verifier itself with the
/// code, so a code that was intercepted cannot be exchanged by whoever
/// intercepted it. It is a secret until the code is exchanged, and leaves
/// through `secret()` alone.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Verifier")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Verifier(pub(super) lunarlight_oauth::Verifier);

#[php_impl]
impl Verifier {
    /// The bytes a verifier and a state are drawn from: 32, as RFC 7636
    /// asks of a verifier in section 4.1, which base64url writes as 43
    /// characters.
    const DRAWN_BYTES: usize = DRAWN_BYTES;

    /// The most characters of a verifier (RFC 7636, section 4.1).
    const MOST_VERIFIER_CHARS: usize = lunarlight_oauth::MOST_VERIFIER_CHARS;

    /// `text`, as a verifier.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where it is shorter than 43 or
    /// longer than `MOST_VERIFIER_CHARS` characters, or holds a character
    /// other than an ASCII letter, a digit, `-`, `.`, `_` or `~`; and a
    /// `ValueError` where it is not UTF-8.
    #[php(sensitive(text))]
    pub fn __construct(text: &Secret) -> Result<Self, PhpException> {
        let made = lunarlight_oauth::Verifier::new(text.text()?);
        made.map(Self).map_err(OAuthError::thrown)
    }

    /// A verifier of `DRAWN_BYTES` drawn from `random`, a
    /// `Random\Randomizer`, or from `random_bytes()` where it is left out.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `unrandom` where the source gave no bytes, with
    /// what it threw before it, and a `TypeError` for a randomizer of
    /// another type.
    pub fn drawn(random: Option<&Zval>) -> Result<Self, PhpException> {
        let drawn = drawing_or(
            random,
            |drawn| lunarlight_oauth::Verifier::drawn(drawn).map_err(Some),
            OAuthError::after,
        );
        drawn.map(Self)
    }

    /// The verifier that writes `bytes`, `DRAWN_BYTES` of them, in
    /// base64url, as RFC 7636 asks in section 4.1.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there are not `DRAWN_BYTES` of them.
    #[php(sensitive(bytes))]
    pub fn from_bytes(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        let bytes = drawn_bytes(bytes)?;
        Ok(Self(lunarlight_oauth::Verifier::from_bytes(&bytes)))
    }

    /// The challenge sent with the browser: the SHA-256 of the verifier in
    /// base64url, for the method `S256`.
    pub fn challenge(&self) -> String {
        self.0.challenge()
    }

    /// The verifier, for the token request that exchanges the code.
    pub fn secret(&self) -> Secret {
        Secret::of_text(self.0.secret())
    }
}

/// The value a client sends with a browser and expects it back with, so
/// that an answer it did not ask for is refused (RFC 6749, section 10.12).
/// It is compared in time that does not depend on where two differ, and
/// leaves through `secret()` alone.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\State")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct State(pub(super) lunarlight_oauth::State);

#[php_impl]
impl State {
    /// The most characters of a state: one longer is no nonce but
    /// something carried through the browser, which belongs in the
    /// client's own session.
    const MOST_STATE_CHARS: usize = lunarlight_oauth::MOST_STATE_CHARS;

    /// `text`, as a state: one the client keeps for itself.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where it is empty, longer than
    /// `MOST_STATE_CHARS`, or holds a character outside printable ASCII and
    /// the space (RFC 6749, appendix A.5); and a `ValueError` where it is
    /// not UTF-8.
    #[php(sensitive(text))]
    pub fn __construct(text: &Secret) -> Result<Self, PhpException> {
        let made = lunarlight_oauth::State::new(text.text()?);
        made.map(Self).map_err(OAuthError::thrown)
    }

    /// A state of `Verifier::DRAWN_BYTES` drawn from `random`, a
    /// `Random\Randomizer`, or from `random_bytes()` where it is left out,
    /// in base64url.
    ///
    /// # Errors
    ///
    /// As `Verifier::drawn()`.
    pub fn drawn(random: Option<&Zval>) -> Result<Self, PhpException> {
        let drawn = drawing_or(
            random,
            |drawn| lunarlight_oauth::State::drawn(drawn).map_err(Some),
            OAuthError::after,
        );
        drawn.map(Self)
    }

    /// The state that writes `bytes`, `Verifier::DRAWN_BYTES` of them, in
    /// base64url.
    ///
    /// # Errors
    ///
    /// A `ValueError` where there are not `Verifier::DRAWN_BYTES` of them.
    #[php(sensitive(bytes))]
    pub fn from_bytes(bytes: BinarySlice<u8>) -> Result<Self, PhpException> {
        let bytes = drawn_bytes(bytes)?;
        Ok(Self(lunarlight_oauth::State::from_bytes(&bytes)))
    }

    /// The state, for the URL it is sent in.
    pub fn secret(&self) -> Secret {
        Secret::of_text(self.0.secret())
    }
}

/// What a browser is sent to the authorization endpoint with. Its
/// parameters are written in one order: `response_type`, `client_id`,
/// `state`, `redirect_uri`, `scope`, `code_challenge` and
/// `code_challenge_method`, then those added with `with()`. It holds the
/// state, so a dump shows none of it.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\Authorization")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Authorization(lunarlight_oauth::Authorization);

#[php_impl]
impl Authorization {
    /// The most bytes of the parameters a browser comes back with that are
    /// read, as they are written.
    const MOST_CALLBACK_BYTES: usize = lunarlight_oauth::MOST_CALLBACK_BYTES;

    /// The most parameters a browser comes back with that are read.
    const MOST_CALLBACK_FIELDS: usize = lunarlight_oauth::MOST_CALLBACK_FIELDS;

    /// A request for a code for the client `client_id`, sending `state` and
    /// the challenge of `verifier`. Each is what keeps the code to the
    /// browser that asked for it, so neither is left out.
    pub fn __construct(client_id: &str, state: &State, verifier: &Verifier) -> Self {
        Self(lunarlight_oauth::Authorization::new(
            client_id,
            &state.0,
            &verifier.0,
        ))
    }

    /// The same request, naming `uri` as where the browser comes back to.
    /// It is sent again with the code, as `Grant::authorizationCode()`
    /// sends it.
    pub fn redirect_uri(&self, uri: &str) -> Self {
        Self(self.0.clone().redirect_uri(uri))
    }

    /// The same request, asking for `scope`: the scopes, joined by spaces.
    pub fn scope(&self, scope: &str) -> Self {
        Self(self.0.clone().scope(scope))
    }

    /// The same request, with the parameter `name` set to `value`: `OpenID`
    /// Connect's `nonce`, or one a service asks for.
    pub fn with(&self, name: &str, value: &str) -> Self {
        Self(self.0.clone().with(name, value))
    }

    /// The same request, written for an authorization endpoint that may be
    /// plain `http` to any host, as `Grant::allowingHttp()` says.
    pub fn allowing_http(&self) -> Self {
        Self(self.0.clone().allowing_http())
    }

    /// The URL of the authorization endpoint `endpoint` with its
    /// parameters, after any query it has (RFC 6749, section 3.1). It holds
    /// the state, and is handed to the browser alone.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_url` where `endpoint` is not one a
    /// credential may be sent to, and of `bad_setting` where a value is
    /// empty, a parameter is named twice, or the redirect URI has a
    /// fragment, which RFC 6749 refuses in section 3.1.2.
    pub fn url(&self, endpoint: &str) -> Result<Secret, PhpException> {
        let url = self.0.url(endpoint).map_err(OAuthError::thrown)?;
        Ok(Secret::of_text(&url))
    }

    /// The code a browser came back with to `url`, the redirect URI with
    /// its query, or the path and query the request names, checked against
    /// the `state` it was sent with and, where the service names itself in
    /// its answer, `issuer` (RFC 9207).
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `malformed` where its parameters are longer than
    /// `MOST_CALLBACK_BYTES`, more than `MOST_CALLBACK_FIELDS`, name one
    /// twice or hold no code; of `wrong_state` where it holds no state or
    /// another; of `wrong_issuer` where `issuer` is given and the answer
    /// names no issuer or another; and of `refused` where it holds an
    /// `error`, named by it where it is a code.
    #[php(sensitive(url))]
    pub fn callback(
        url: &str,
        state: &State,
        issuer: Option<&str>,
    ) -> Result<Secret, PhpException> {
        let code = lunarlight_oauth::callback(url, &state.0, issuer).map_err(OAuthError::thrown)?;
        Ok(Secret::of_text(&code))
    }
}

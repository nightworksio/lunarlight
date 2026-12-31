//! `Lunarlight\OAuth\AccessTokens`, the JWT access tokens an API takes,
//! checked against their issuers' keys (RFC 9068), `TokenForm`, how an
//! issuer writes one, and `AccessToken`, what a token that was taken says,
//! over the crate's.

use std::time::Duration;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_crypto_native::AwsLc;

use super::keys::Recipe;
use super::sending::sending;
use super::{OAuthError, ProviderKeys, Refused, seconds};
use crate::at::At;
use crate::crypto::{Algorithm, at_once};
use crate::secret::Secret;
use crate::steps::Steps;
use crate::thrown::never_made;
use crate::time::{date, told};

/// How an issuer writes an access token, so that one is told from an ID
/// token of the same issuer, which is signed by the same keys: RFC 9068's,
/// or one of the issuer's own, as `Vendors\` names them for the services
/// that write their own.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\TokenForm")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct TokenForm(pub(super) lunarlight_oauth::TokenForm);

#[php_impl]
impl TokenForm {
    /// Refuses to make one: only its factories do (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// As RFC 9068 (section 2) has it: a `typ` of `at+jwt`, the client in
    /// `client_id`, the token's id in `jti`, its scopes in `scope`, cut at
    /// each space, and the roles in `roles`.
    pub fn rfc9068() -> Self {
        Self(lunarlight_oauth::TokenForm::rfc9068())
    }

    /// A form of an issuer of its own, which names the client in `client`
    /// and writes the rest as RFC 9068 does, with no `typ` asked: a builder
    /// says what tells its access tokens from its ID tokens.
    pub fn plain(client: &str) -> Self {
        Self(lunarlight_oauth::TokenForm::plain(client))
    }

    /// It, with the token's own id in `claim`, in place of `jti`.
    pub fn id_in(&self, claim: &str) -> Self {
        Self(self.0.clone().id_in(claim))
    }

    /// It, for an issuer that gives a token no id of its own.
    pub fn without_id(&self) -> Self {
        Self(self.0.clone().without_id())
    }

    /// It, with the scopes in `claim`, cut at each space.
    pub fn scopes_in(&self, claim: &str) -> Self {
        Self(self.0.clone().scopes_in(claim))
    }

    /// It, with the scopes in `claim`, written as a list.
    pub fn scopes_listed_in(&self, claim: &str) -> Self {
        Self(self.0.clone().scopes_listed_in(claim))
    }

    /// It, with the roles in the list `path` leads to, the outermost claim
    /// first: `['realm_access', 'roles']` is the `roles` of the object
    /// `realm_access`. A token without that list has no roles.
    pub fn roles_in(&self, path: Steps<'_>) -> Self {
        Self(self.0.clone().roles_in(&path.all()))
    }

    /// It, where a token that makes the claim `claim` is an access token,
    /// as the issuer writes it into no ID token.
    pub fn told_by_claim(&self, claim: &str) -> Self {
        Self(self.0.clone().told_by_claim(claim))
    }

    /// It, where a token whose claim `claim` is `text` is an access token,
    /// as the issuer writes another text there into an ID token.
    pub fn told_by_text(&self, claim: &str, text: &str) -> Self {
        Self(self.0.clone().told_by_text(claim, text))
    }

    /// It, where a token whose client is not among its audiences is an
    /// access token, for an issuer that knows an API by another name than
    /// any client's.
    pub fn told_by_audience(&self) -> Self {
        Self(self.0.clone().told_by_audience())
    }

    /// It, for `issuer` alone: the keys of any other are refused with it.
    pub fn of_issuer(&self, issuer: &str) -> Self {
        Self(self.0.clone().of_issuer(issuer))
    }

    /// It, where a token for `audience` is one nobody but its issuer can
    /// check, such as one for the issuer's own API, and is refused.
    pub fn never_for(&self, audience: &str) -> Self {
        Self(self.0.clone().never_for(audience))
    }
}

/// What an `AccessTokens` is made of, made again into the crate's own for
/// each change, as `ProviderKeys` is.
#[derive(Clone)]
struct Accepting {
    keys: Recipe,
    form: Option<lunarlight_oauth::TokenForm>,
    audience: String,
    algorithms: Vec<lunarlight_crypto::Algorithm>,
    issuers: Vec<(Recipe, Option<lunarlight_oauth::TokenForm>)>,
    audiences: Vec<String>,
    leeway: Option<Duration>,
}

impl Accepting {
    /// The crate's tokens of this recipe.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where a form cannot tell an access
    /// token from an ID token, is of another issuer, or names a claim by
    /// nothing, or its issuer is a template.
    fn made(&self) -> Result<lunarlight_oauth::AccessTokens, PhpException> {
        let (keys, audience) = (self.keys.made()?, self.audience.as_str());
        let mut made = match &self.form {
            Some(form) => {
                let made = lunarlight_oauth::AccessTokens::of_form(
                    keys,
                    form.clone(),
                    audience,
                    &self.algorithms,
                );
                made.map_err(OAuthError::thrown)?
            }
            None => lunarlight_oauth::AccessTokens::new(keys, audience, &self.algorithms),
        };
        for (keys, form) in &self.issuers {
            let keys = keys.made()?;
            made = match form {
                Some(form) => made
                    .with_form(keys, form.clone())
                    .map_err(OAuthError::thrown)?,
                None => made.with_issuer(keys),
            };
        }
        for audience in &self.audiences {
            made = made.with_audience(audience);
        }
        if let Some(leeway) = self.leeway {
            made = made.leeway(leeway);
        }
        Ok(made)
    }
}

/// The JWT access tokens an API takes (RFC 9068): signed by the keys of
/// an issuer it trusts under an algorithm it names, for its audience, in
/// their time, written as their issuer's form has it. Each issuer's keys
/// are fetched and kept as its `ProviderKeys` says, for this object alone,
/// through the callable handed to `check()`.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\AccessTokens")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AccessTokens {
    accepting: Accepting,
    tokens: lunarlight_oauth::AccessTokens,
}

impl AccessTokens {
    /// The tokens of `accepting`.
    ///
    /// # Errors
    ///
    /// As `Accepting::made`.
    fn of(accepting: Accepting) -> Result<Self, PhpException> {
        Ok(Self {
            tokens: accepting.made()?,
            accepting,
        })
    }

    /// The same tokens, with `change` made to what they take.
    ///
    /// # Errors
    ///
    /// As `Accepting::made`.
    fn changed(&self, change: impl FnOnce(&mut Accepting)) -> Result<Self, PhpException> {
        let mut accepting = self.accepting.clone();
        change(&mut accepting);
        Self::of(accepting)
    }
}

#[php_impl]
impl AccessTokens {
    /// How many seconds the clock of an issuer may be off by, by default.
    const LEEWAY: u64 = lunarlight_oauth::AccessTokens::LEEWAY.as_secs();

    /// The tokens `keys`' issuer signs under one of `algorithms`, for
    /// `audience`, written as `form` has it, or as RFC 9068 has it where it
    /// is left out.
    ///
    /// # Errors
    ///
    /// An `OAuthError` of `bad_setting` where the form cannot tell an
    /// access token from an ID token, is of another issuer, or names a
    /// claim by nothing; and where the issuer is a template, as
    /// `https://id.example/{tenant}` is, which is the issuer of no token.
    /// A `TypeError` where one of `algorithms` is no `Crypto\Algorithm`.
    pub fn __construct(
        keys: &ProviderKeys,
        audience: &str,
        algorithms: &ZendHashTable,
        form: Option<&TokenForm>,
    ) -> Result<Self, PhpException> {
        Self::of(Accepting {
            keys: keys.recipe.clone(),
            form: form.map(|form| form.0.clone()),
            audience: audience.to_owned(),
            algorithms: Algorithm::list(algorithms)?,
            issuers: Vec::new(),
            audiences: Vec::new(),
            leeway: None,
        })
    }

    /// The same tokens, and those of `keys`' issuer too, written as `form`
    /// has it, or as RFC 9068 has it where it is left out.
    ///
    /// # Errors
    ///
    /// As the constructor's.
    pub fn with_issuer(
        &self,
        keys: &ProviderKeys,
        form: Option<&TokenForm>,
    ) -> Result<Self, PhpException> {
        let issuer = (keys.recipe.clone(), form.map(|form| form.0.clone()));
        self.changed(|accepting| accepting.issuers.push(issuer))
    }

    /// The same tokens, and those for `audience` too.
    ///
    /// # Errors
    ///
    /// None the audience makes: what else they take was read already.
    pub fn with_audience(&self, audience: &str) -> Result<Self, PhpException> {
        let audience = audience.to_owned();
        self.changed(|accepting| accepting.audiences.push(audience))
    }

    /// The same tokens, read with `leeway` seconds for a clock that is off.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below zero.
    pub fn leeway(&self, leeway: i64) -> Result<Self, PhpException> {
        let leeway = seconds(leeway)?;
        self.changed(|accepting| accepting.leeway = Some(leeway))
    }

    /// The issuers whose tokens it takes, in the order they were named.
    #[php(getter)]
    pub fn get_issuers(&self) -> Vec<String> {
        self.tokens.issuers().map(str::to_owned).collect()
    }

    /// What `presented`, the token a request carried, says, once it is
    /// checked, its issuer's keys fetched through `send`, a callable that
    /// takes a `Lunarlight\Http\Request` and answers its
    /// `Lunarlight\Http\Response`, at the time `clock` tells, or PHP's own
    /// where it is left out.
    ///
    /// # Errors
    ///
    /// A `Refused` that says why it is refused, as its `$kind` names it in
    /// the order it is asked: `malformed`, `wrong_algorithm`,
    /// `wrong_issuer`, `wrong_type`, `bound`, `wrong_audience`, `expired`,
    /// `not_yet_valid`, `unknown_key`, `unfit_key` and `wrong_signature`;
    /// and `unchecked` where its issuer's keys could not be had, with the
    /// `OAuthError` why as its `$unchecked`, and what `send` threw before
    /// that. A `TypeError` where `send` is no callable or answered no
    /// `Response`, or the clock is of another type, and a `ValueError`
    /// where `presented` is not UTF-8.
    #[php(sensitive(presented))]
    pub fn check(
        &self,
        send: &Zval,
        presented: &Secret,
        clock: Option<&Zval>,
    ) -> Result<AccessToken, PhpException> {
        let (presented, at) = (presented.text()?, At(told(clock)?));
        let verifier = AwsLc::verifying();
        let checked = sending(
            send,
            |sent| {
                let checked = async {
                    let checked = self
                        .tokens
                        .check(sent, &at, &verifier, presented.expose())
                        .await;
                    checked.map_err(Some)
                };
                at_once(checked, None)
            },
            refused,
        );
        checked.map(AccessToken)
    }
}

/// The `Refused` a check answered, with what the sender threw before it;
/// or the failure of a check that did not end at once, which no port of
/// the extension's makes. That failure is made before it is known to be
/// needed, as `OAuthError::after` makes its own, since a branch for it
/// would be code no check runs.
pub(super) fn refused(
    refused: Option<lunarlight_oauth::Refused>,
    previous: Option<Zval>,
) -> PhpException {
    let waited = OAuthError::after(None, None);
    refused.map_or(waited, |refused| Refused::thrown(refused, previous))
}

/// What an access token that was taken says: who it is of and for, what
/// it grants, and its other claims. Its subject and its id name a person
/// or a session, so each leaves through a method alone and no printing
/// shows them.
#[php_class]
#[php(name = "Lunarlight\\OAuth\\AccessToken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct AccessToken(pub(super) lunarlight_oauth::AccessToken);

#[php_impl]
impl AccessToken {
    /// Refuses to make one: only a check does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// Its issuer, where it names one.
    #[php(getter)]
    pub fn get_issuer(&self) -> Option<String> {
        self.0.issuer().map(str::to_owned)
    }

    /// Whom it is for.
    #[php(getter)]
    pub fn get_audiences(&self) -> Vec<String> {
        self.0.audiences().to_vec()
    }

    /// The client it was given to, where it names one.
    #[php(getter)]
    pub fn get_client_id(&self) -> Option<String> {
        self.0.client_id().map(str::to_owned)
    }

    /// When it was issued, where it says, as a `DateTimeImmutable`.
    ///
    /// # Errors
    ///
    /// Memory for the date.
    #[php(getter)]
    pub fn get_issued(&self) -> Result<Option<Zval>, PhpException> {
        self.0.issued().map(date).transpose()
    }

    /// When it ends, where it says, as a `DateTimeImmutable`.
    ///
    /// # Errors
    ///
    /// Memory for the date.
    #[php(getter)]
    pub fn get_expires(&self) -> Result<Option<Zval>, PhpException> {
        self.0.expires().map(date).transpose()
    }

    /// The scopes it grants.
    #[php(getter)]
    pub fn get_scopes(&self) -> Vec<String> {
        self.0.scopes().to_vec()
    }

    /// The roles it grants, where its form says where they are.
    #[php(getter)]
    pub fn get_roles(&self) -> Vec<String> {
        self.0.roles().to_vec()
    }

    /// The groups it names (RFC 9068, section 2.2.3.1).
    #[php(getter)]
    pub fn get_groups(&self) -> Vec<String> {
        self.0.groups().to_vec()
    }

    /// The entitlements it names (RFC 9068, section 2.2.3.1).
    #[php(getter)]
    pub fn get_entitlements(&self) -> Vec<String> {
        self.0.entitlements().to_vec()
    }

    /// Its subject, where it names one: the person or the client it was
    /// given for.
    pub fn subject(&self) -> Option<String> {
        self.0.subject().map(str::to_owned)
    }

    /// Its own id, where it has one: what a revocation list or a replay
    /// check knows it by.
    pub fn id(&self) -> Option<String> {
        self.0.id().map(str::to_owned)
    }

    /// The claim `name`, where it is text.
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name).map(str::to_owned)
    }

    /// That it grants every scope of `scopes`.
    ///
    /// # Errors
    ///
    /// A `Refused` of `insufficient_scope` where it lacks one, whose
    /// `BearerChallenge` answers `403`.
    pub fn granted(&self, scopes: Steps<'_>) -> Result<(), PhpException> {
        self.0
            .granted(&scopes.all())
            .map_err(|refused| Refused::thrown(refused, None))
    }
}

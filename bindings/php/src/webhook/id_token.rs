//! An ID token of `OpenID` Connect, checked against the rules of the party that
//! asked for it.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};
use lunarlight_bridge::Failure;
use lunarlight_bridge::secret::Secret;
use lunarlight_bridge::webhook as bridge;
use serde_json::{Map, Value, json};

use super::{Jwks, Verified, dumped, refusal};
use crate::bridged::Lent;
use crate::{bridged, failure, time};

/// What a token is called where it is refused as malformed.
const WHAT: &str = "id_token";

/// What an ID token is held to, as the bridge reads the rules.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\IdTokenRules")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[derive(Clone)]
pub struct IdTokenRules {
    /// Every rule but the nonce, the access token and the code, by the
    /// bridge's names.
    rules: Map<String, Value>,
    /// What was issued with the token, each held as the bridge's secret
    /// handle, which is lent to each check.
    nonce: Option<Secret>,
    access_token: Option<Secret>,
    code: Option<Secret>,
}

#[php_impl]
impl IdTokenRules {
    /// The rules, as every language's `IdTokenRules` holds them: a token of one
    /// of `issuers`, for `audiences`, signed with one of `algorithms`, and
    /// each of `claims` a pattern by the name of the claim it holds. `within`
    /// holds what else it is held within, each where there is one: the
    /// durations, in seconds, `leeway`, `maxAge` and `lifetime`;
    /// `fewestRsaBits`, which raises the fewest bits an RSA key is taken
    /// with; and `profile`, `id_token` where it is left out, or `jwt`, a
    /// bearer token that need name no `sub` or `iat`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where no issuer or no audience is given, where an
    /// algorithm is not one a token is signed with, where a duration or the
    /// bits are below zero, and where the profile is neither; a `TypeError`
    /// where a duration or the bits are no whole number, or a pattern or
    /// the profile no text.
    #[php(sensitive(nonce, claims))]
    pub fn __construct(
        issuers: Vec<String>,
        audiences: Vec<String>,
        party: Option<String>,
        nonce: Option<String>,
        algorithms: Vec<String>,
        within: &ZendHashTable,
        claims: &ZendHashTable,
    ) -> Result<Self, PhpException> {
        if issuers.is_empty() || audiences.is_empty() {
            return Err(failure::value_error(
                "an ID token is held to one issuer and one audience at least",
            ));
        }
        if !algorithms
            .iter()
            .all(|name| bridge::is_token_algorithm(name))
        {
            return Err(failure::value_error(
                "a token is signed with RS256, RS384, RS512, PS256, PS384, PS512, ES256, ES384 or EdDSA",
            ));
        }
        let mut rules = Map::new();
        rules.insert("issuers".to_owned(), Value::from(issuers));
        rules.insert("audiences".to_owned(), Value::from(audiences));
        if let Some(party) = party {
            rules.insert("party".to_owned(), json!(party));
        }
        rules.insert("algorithms".to_owned(), Value::from(algorithms));
        for (given, name, said) in [
            ("leeway", "leeway", DURATION),
            ("maxAge", "max_age", DURATION),
            ("lifetime", "lifetime", DURATION),
            ("fewestRsaBits", "fewest_rsa_bits", BITS),
        ] {
            if let Some(count) = whole(within, given, said)? {
                rules.insert(name.to_owned(), json!(count));
            }
        }
        if let Some(profile) = within.get("profile").filter(|profile| !profile.is_null()) {
            let profile = profile
                .str()
                .ok_or_else(|| failure::type_error("a profile is a text"))?;
            if !PROFILES.contains(&profile) {
                return Err(failure::value_error(
                    "a token is held to the profile id_token or jwt",
                ));
            }
            rules.insert("profile".to_owned(), json!(profile));
        }
        let mut held = Map::new();
        for (name, pattern) in claims {
            let pattern = pattern.str().ok_or_else(|| {
                failure::type_error("a claim is held to a pattern that is a text")
            })?;
            held.insert(name.to_string(), json!(pattern));
        }
        rules.insert("claims".to_owned(), Value::Object(held));
        Ok(Self {
            rules,
            nonce: nonce.map(|nonce| Secret::new(nonce.as_bytes(), None)),
            access_token: None,
            code: None,
        })
    }

    /// These rules, and the access token issued with the token, which its
    /// `at_hash` has to name where it carries one.
    #[php(sensitive(token))]
    pub fn with_access_token(&self, token: &str) -> Self {
        Self {
            access_token: Some(Secret::new(token.as_bytes(), None)),
            ..self.clone()
        }
    }

    /// These rules, and the authorization code issued with the token, which
    /// its `c_hash` has to name where it carries one.
    #[php(sensitive(code))]
    pub fn with_code(&self, code: &str) -> Self {
        Self {
            code: Some(Secret::new(code.as_bytes(), None)),
            ..self.clone()
        }
    }

    /// These rules, and that the token carries the hash of what they name
    /// as issued with it: its `at_hash` where an access token is given, and
    /// its `c_hash` where a code is. A token that lacks one is refused as
    /// `wrong_claim` of it.
    pub fn with_required_hashes(&self) -> Self {
        let mut rules = self.clone();
        rules
            .rules
            .insert("require_hashes".to_owned(), Value::Bool(true));
        rules
    }

    /// What `token` says, where it is signed by one of `keys` and keeps to the
    /// rules at the time `clock`, a `Lunarlight\Clock\Clock` or a PSR-20
    /// `ClockInterface`, tells: PHP's own, where it is left out. The clock is
    /// asked once, before the token is read.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the token is refused; a `TypeError` where `clock` is
    /// neither or its `now()` answers no date; and what its `now()` throws, as
    /// it is.
    #[php(sensitive(token))]
    pub fn check(
        &self,
        token: BinarySlice<u8>,
        keys: &Jwks,
        clock: Option<&Zval>,
    ) -> Result<IdToken, PhpException> {
        let now = time::told(clock)?;
        let mut lent = Lent::default();
        let mut request = self.request(token, now, &mut lent)?;
        request.insert("jwks".to_owned(), keys.0.clone());
        let request = Value::Object(request).to_string();
        bridge::check_id_token(&request, &lent.all())
            .map(IdToken)
            .map_err(|failure| refusal(&failure))
    }

    /// `token` held to the rules with no key at the time `clock` tells, as
    /// `check` asks it: its form, a critical member of its header, its
    /// algorithm, its issuer, its audience and authorized party, and its
    /// times. It answers which keys check it, and `check` then checks the
    /// whole token, its signature first.
    ///
    /// Nothing is proven by it. It refuses a token that cannot pass before
    /// keys are fetched for it, and so tells whoever presents a token which
    /// of these rules it passes, forged or not. It never asks the nonce,
    /// how long ago the user signed in, or the claims' patterns.
    ///
    /// # Errors
    ///
    /// A `Refused`, of why the token is refused, in the order
    /// `check` asks the same, and what `check` throws of `clock`.
    #[php(sensitive(token))]
    pub fn screen(
        &self,
        token: BinarySlice<u8>,
        clock: Option<&Zval>,
    ) -> Result<Screened, PhpException> {
        let now = time::told(clock)?;
        let mut lent = Lent::default();
        let request = Value::Object(self.request(token, now, &mut lent)?).to_string();
        let screened =
            bridge::screen_id_token(&request, &lent.all()).map_err(|failure| refusal(&failure))?;
        let screened = bridged::read(&screened)?;
        let said = |name: &str| {
            screened
                .get(name)
                .and_then(Value::as_str)
                .map(str::to_owned)
        };
        Ok(Screened {
            issuer: said("issuer").unwrap_or_default(),
            key_id: said("key_id"),
        })
    }

    /// What a dump shows of it: the redaction of its rules, which hold the
    /// claims a token must carry, and of each of the nonce, the access
    /// token and the code that was issued with the token.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let issued = [
            ("nonce", &self.nonce),
            ("accessToken", &self.access_token),
            ("code", &self.code),
        ];
        let held: Vec<&str> = std::iter::once("rules")
            .chain(
                issued
                    .iter()
                    .filter(|(_, held)| held.is_some())
                    .map(|(name, _)| *name),
            )
            .collect();
        dumped(&[], &held)
    }
}

/// The profiles a token is held to, as the bridge names them.
const PROFILES: [&str; 2] = ["id_token", "jwt"];

impl IdTokenRules {
    /// What the bridge is handed of `token` at `now`, with every rule but
    /// the keys: the token, and what was issued with it, each a secret in
    /// `lent`, named by its place.
    ///
    /// # Errors
    ///
    /// A `Refused` where `token` is not UTF-8, as no token is.
    fn request<'a>(
        &'a self,
        token: BinarySlice<u8>,
        now: jiff::Timestamp,
        lent: &mut Lent<'a>,
    ) -> Result<Map<String, Value>, PhpException> {
        // A token is base64url and two dots, so one that is not UTF-8 is not
        // a token, and is refused as the engine refuses any other that is
        // not.
        let token: &[u8] = token.into();
        if std::str::from_utf8(token).is_err() {
            return Err(refusal(&Failure::new("malformed", WHAT).with("what", WHAT)));
        }
        let mut request = self.rules.clone();
        let token = lent.hand(Secret::new(token, None));
        request.insert("token".to_owned(), json!(token));
        for (name, held) in [
            ("nonce", &self.nonce),
            ("access_token", &self.access_token),
            ("code", &self.code),
        ] {
            if let Some(held) = held {
                request.insert(name.to_owned(), json!(lent.lend(held)));
            }
        }
        request.insert("now".to_owned(), json!(now.to_string()));
        Ok(request)
    }
}

/// A token that passed the screen: which keys check it. Nothing is proven
/// by it.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\Screened")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Screened {
    issuer: String,
    key_id: Option<String>,
}

#[php_impl]
impl Screened {
    /// Who issued it, as the rules name it: whose keys check it.
    #[php(getter)]
    pub fn get_issuer(&self) -> String {
        self.issuer.clone()
    }

    /// The key its header names, its `kid`, or nothing: the only key of the
    /// issuer's set.
    #[php(getter)]
    pub fn get_key_id(&self) -> Option<String> {
        self.key_id.clone()
    }
}

/// What a duration is refused with: where it is no whole number, and where
/// it is below zero.
const DURATION: [&str; 2] = [
    "a duration is a whole number of seconds",
    "a duration is a number of seconds, from zero",
];

/// What a number of bits is refused with, as a duration is.
const BITS: [&str; 2] = [
    "a number of bits is a whole number",
    "a number of bits is a whole number, from zero",
];

/// The whole number `name` of `within`, from zero, where it holds one,
/// refused with what `said` says.
fn whole(within: &ZendHashTable, name: &str, said: [&str; 2]) -> Result<Option<u64>, PhpException> {
    let [no_whole, below_zero] = said;
    let Some(count) = within.get(name).filter(|count| !count.is_null()) else {
        return Ok(None);
    };
    let count = count.long().ok_or_else(|| failure::type_error(no_whole))?;
    u64::try_from(count)
        .map(Some)
        .map_err(|_| failure::value_error(below_zero))
}

/// What a checked ID token says. Nothing shows who it is about.
#[php_class]
#[php(name = "Lunarlight\\Webhook\\IdToken")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct IdToken(pub(super) bridge::IdToken);

impl IdToken {
    /// What the token says by `name`, `issuer` or `subject`.
    fn said(&self, name: &str) -> Result<String, PhpException> {
        let said = bridged::read(&self.0.said())?;
        Ok(said
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned())
    }
}

#[php_impl]
impl IdToken {
    /// Who issued it.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(getter)]
    pub fn get_issuer(&self) -> Result<String, PhpException> {
        self.said("issuer")
    }

    /// That it was presented, which token it is, and until when it holds.
    #[php(getter)]
    pub fn get_verified(&self) -> Verified {
        Verified::new(self.0.verified())
    }

    /// Who it is about, at its issuer.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    pub fn subject(&self) -> Result<String, PhpException> {
        self.said("subject")
    }

    /// The claim `name` as text: a text as it is, and a number or a boolean
    /// as JSON writes it. Nothing where it is left out or is anything else.
    pub fn claim(&self, name: &str) -> Option<String> {
        self.0.claim(name)
    }

    /// What a dump shows of it: who issued it, and the redaction of whom it
    /// is about and of its claims.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let issuer = self.said("issuer")?;
        dumped(&[("issuer", Some(&issuer))], &["subject", "claims"])
    }
}

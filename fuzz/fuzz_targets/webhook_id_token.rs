//! `lunarlight_webhook::openid::Rules::check` holds a token its issuer
//! signed to every rule, and never stops the process.
//!
//! The fuzzer writes the token's header and its claims, the rules and the
//! time, and the target signs the token with an Ed25519 key of its own, so
//! the check reaches what the token says, where a token nobody signed stops
//! at its signature. What the check answers is held to what it was asked:
//!
//! - a token it takes is the issuer's, for the audience, signed with an
//!   algorithm the rules accept, accepted until no earlier than now, and
//!   named by `openid:` and the SHA-256 of what it signs, in lower-case hex;
//! - where the rules name a nonce, an access token or a code, a token it
//!   takes carries the nonce, and its `at_hash` and `c_hash`, where it
//!   carries them, are the left half of their SHA-512, as Ed25519 hashes;
//!   where the rules require the hashes, it carries each of what they name;
//! - the screen with no key takes every token the check takes;
//! - the same token checked against another key of the same name is
//!   refused, since that key signed nothing.
//!
//! Each signature is made and checked by the pure implementation of the
//! ports, which answers at once.

#![no_main]

use std::future::Future;
use std::sync::LazyLock;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jiff::Timestamp;
use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::{Algorithm, Hash, JwkSet, Material, PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeClock, FakeRandom, answered};
use lunarlight_webhook::ProofKind;
use lunarlight_webhook::openid::{ALGORITHMS, Rules};
use serde_json::{Map, Value, json};

const ISSUER: &str = "https://token.actions.example";
const AUDIENCE: &str = "https://hooks.example";
/// More claims of its own than a token of an issuer carries.
const MOST_CLAIMS: usize = 8;
/// More claim patterns than rules state.
const MOST_PATTERNS: usize = 4;

/// The key the target signs with, and the set that names it and the one
/// that names another key by the same id.
struct Signing {
    private: PrivateKey,
    keys: JwkSet,
    other: JwkSet,
}

/// The Ed25519 key of 32 times `byte` as its seed, in the PKCS#8 of RFC 8410,
/// and its public half as a key of the set, named `one`.
fn pair(byte: u8) -> (PrivateKey, Value) {
    let mut der = vec![
        0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20,
    ];
    der.extend([byte; 32]);
    let private = PrivateKey::from_pkcs8(Secret::new(der)).expect("a seed makes a key");
    let public = signer()
        .public_half(&private)
        .expect("a key has a public half");
    let Material::Ed25519(x) = public.material() else {
        panic!("the key is an Ed25519 key");
    };
    let key =
        json!({ "kty": "OKP", "crv": "Ed25519", "x": URL_SAFE_NO_PAD.encode(x), "kid": "one" });
    (private, key)
}

fn set(key: Value) -> JwkSet {
    JwkSet::read(json!({ "keys": [key] }).to_string().as_bytes()).expect("the set is in its form")
}

static SIGNING: LazyLock<Signing> = LazyLock::new(|| {
    let (private, key) = pair(7);
    let (_, other) = pair(8);
    Signing {
        private,
        keys: set(key),
        other: set(other),
    }
});

fn signer() -> RustCrypto<FakeRandom> {
    RustCrypto::new(FakeRandom::seeded(7))
}

/// What `future` answers when it is polled once. One that waits is a
/// finding: nothing here waits for anything.
fn at_once<T>(future: impl Future<Output = T>) -> T {
    answered(future).expect("the verifier waited, and the pure one never does")
}

#[derive(Debug, Arbitrary)]
enum Head {
    /// `EdDSA`, naming the key or not.
    EdDsa { named: bool },
    /// Ed25519 by the name of its curve.
    Curve,
    /// Another algorithm, by the name the fuzzer writes.
    Named(String),
    /// Members the fuzzer writes, beside `EdDSA` and the key's name.
    Members(Vec<(String, Claim)>),
}

/// A value of a claim the fuzzer writes.
#[derive(Debug, Arbitrary)]
enum Claim {
    Text(String),
    Number(i64),
    Bool(bool),
    Null,
    List(Vec<String>),
}

impl Claim {
    fn value(&self) -> Value {
        match self {
            Self::Text(text) => json!(text),
            Self::Number(number) => json!(number),
            Self::Bool(bool) => json!(bool),
            Self::Null => Value::Null,
            Self::List(texts) => json!(texts),
        }
    }
}

/// An `at_hash` or a `c_hash`, as a token carries it.
#[derive(Debug, Arbitrary)]
enum Carried {
    Absent,
    /// The left half of the SHA-512 of the text, as an Ed25519 token names it.
    Half(String),
    /// The left half of its SHA-256, which another algorithm names it by.
    HalfBySha256(String),
    Written(Claim),
}

impl Carried {
    fn value(&self) -> Option<Value> {
        match self {
            Self::Absent => None,
            Self::Half(text) => Some(json!(half(Hash::Sha512, text))),
            Self::HalfBySha256(text) => Some(json!(half(Hash::Sha256, text))),
            Self::Written(claim) => Some(claim.value()),
        }
    }
}

/// The left half of the hash of `text` by `hash`, in base64url.
/// A text the fuzzer chose, or none, held as a secret.
fn secret(u: &mut arbitrary::Unstructured<'_>) -> arbitrary::Result<Option<Secret<String>>> {
    Ok(Option::<String>::arbitrary(u)?.map(Secret::new))
}

fn half(hash: Hash, text: &str) -> String {
    let digest = hash.digest(text.as_bytes());
    URL_SAFE_NO_PAD.encode(&digest[..digest.len() / 2])
}

/// A claim of a time, as many seconds from now as given, or written as the
/// fuzzer writes it.
#[derive(Debug, Arbitrary)]
enum Time {
    Absent,
    From(i32),
    Written(Claim),
}

impl Time {
    fn value(&self, now: i64) -> Option<Value> {
        match self {
            Self::Absent => None,
            Self::From(seconds) => Some(json!(now.saturating_add(i64::from(*seconds)))),
            Self::Written(claim) => Some(claim.value()),
        }
    }
}

#[derive(Debug, Arbitrary)]
struct Token {
    head: Head,
    ours: bool,
    issuer: String,
    for_us: bool,
    audiences: Vec<String>,
    subject: Option<String>,
    party: Option<String>,
    issued: Time,
    not_before: Time,
    expires: Time,
    signed_in: Time,
    nonce: Option<String>,
    at_hash: Carried,
    c_hash: Carried,
    claims: Vec<(String, Claim)>,
    now: i64,
    asked: Asked,
}

/// The rules the fuzzer states, beside the issuer and the audience. What
/// the rules hold as a secret is held as one here too.
#[derive(Debug, Arbitrary)]
struct Asked {
    jwt: bool,
    party: Option<String>,
    #[arbitrary(with = secret)]
    nonce: Option<Secret<String>>,
    #[arbitrary(with = secret)]
    access_token: Option<Secret<String>>,
    #[arbitrary(with = secret)]
    code: Option<Secret<String>>,
    require_hashes: bool,
    algorithms: Option<Vec<u8>>,
    leeway: u16,
    max_age: Option<u32>,
    lifetime: Option<u32>,
    fewest_rsa_bits: u16,
    patterns: Vec<(String, String)>,
}

impl Asked {
    fn rules(&self) -> Rules {
        let rules = if self.jwt {
            Rules::jwt(ISSUER, AUDIENCE)
        } else {
            Rules::new(ISSUER, AUDIENCE)
        };
        let mut rules = rules
            .leeway(Duration::from_secs(self.leeway.into()))
            .fewest_rsa_bits(self.fewest_rsa_bits.into());
        if let Some(party) = &self.party {
            rules = rules.party(party.as_str());
        }
        if let Some(nonce) = &self.nonce {
            rules = rules.nonce(nonce.clone());
        }
        if let Some(access_token) = &self.access_token {
            rules = rules.access_token(access_token.clone());
        }
        if let Some(code) = &self.code {
            rules = rules.code(code.clone());
        }
        if self.require_hashes {
            rules = rules.require_hashes();
        }
        if let Some(algorithms) = self.algorithms() {
            rules = rules.algorithms(&algorithms);
        }
        if let Some(max_age) = self.max_age {
            rules = rules.max_age(Duration::from_secs(max_age.into()));
        }
        if let Some(lifetime) = self.lifetime {
            rules = rules.lifetime(Duration::from_secs(lifetime.into()));
        }
        for (name, pattern) in self.patterns.iter().take(MOST_PATTERNS) {
            rules = rules.claim(name.as_str(), pattern.as_str());
        }
        rules
    }

    fn algorithms(&self) -> Option<Vec<Algorithm>> {
        let picked = self.algorithms.as_ref()?;
        Some(
            picked
                .iter()
                .map(|at| ALGORITHMS[usize::from(*at) % ALGORITHMS.len()])
                .collect(),
        )
    }
}

impl Token {
    fn head(&self) -> Value {
        match &self.head {
            Head::EdDsa { named: true } => json!({ "alg": "EdDSA", "kid": "one" }),
            Head::EdDsa { named: false } => json!({ "alg": "EdDSA" }),
            Head::Curve => json!({ "alg": "Ed25519", "kid": "one" }),
            Head::Named(alg) => json!({ "alg": alg, "kid": "one" }),
            Head::Members(members) => {
                let mut head = Map::new();
                head.insert("alg".to_owned(), json!("EdDSA"));
                head.insert("kid".to_owned(), json!("one"));
                for (name, claim) in members.iter().take(MOST_CLAIMS) {
                    head.insert(name.clone(), claim.value());
                }
                Value::Object(head)
            }
        }
    }

    fn claims(&self, now: i64) -> Map<String, Value> {
        let mut claims = Map::new();
        let issuer = if self.ours {
            ISSUER
        } else {
            self.issuer.as_str()
        };
        claims.insert("iss".to_owned(), json!(issuer));
        let mut audiences = self.audiences.clone();
        if self.for_us {
            audiences.push(AUDIENCE.to_owned());
        }
        let audience = match audiences.as_slice() {
            [one] => json!(one),
            many => json!(many),
        };
        claims.insert("aud".to_owned(), audience);
        let named = [
            ("sub", self.subject.as_ref().map(|text| json!(text))),
            ("azp", self.party.as_ref().map(|text| json!(text))),
            ("nonce", self.nonce.as_ref().map(|text| json!(text))),
            ("iat", self.issued.value(now)),
            ("nbf", self.not_before.value(now)),
            ("exp", self.expires.value(now)),
            ("auth_time", self.signed_in.value(now)),
            ("at_hash", self.at_hash.value()),
            ("c_hash", self.c_hash.value()),
        ];
        for (name, value) in named {
            if let Some(value) = value {
                claims.insert(name.to_owned(), value);
            }
        }
        // Written last, so that a claim of the fuzzer's may take the place
        // of any above.
        for (name, claim) in self.claims.iter().take(MOST_CLAIMS) {
            claims.insert(name.clone(), claim.value());
        }
        claims
    }
}

/// The compact token of `head` and `claims`, signed by the target's key.
fn signed(head: &Value, claims: &Map<String, Value>) -> String {
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let input = format!("{}.{}", part(head), part(&Value::Object(claims.clone())));
    let signature = signer()
        .signed(
            Algorithm::Ed25519,
            SigningKey::Private(&SIGNING.private),
            input.as_bytes(),
        )
        .expect("the key signs with Ed25519");
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature))
}

fuzz_target!(|token: Token| {
    let at = Timestamp::from_second(token.now).unwrap_or(Timestamp::UNIX_EPOCH);
    let now = at.as_second();
    let clock = FakeClock::at(at);
    let claims = token.claims(now);
    let compact = signed(&token.head(), &claims);
    let rules = token.asked.rules();
    let verifier = RustCrypto::verifying();

    let checked = at_once(rules.check(&verifier, &compact, &SIGNING.keys, &clock));
    let screened = rules.screen(&compact, &clock);
    match &screened {
        Ok(screened) => drop((screened.issuer().len(), format!("{screened:?}"))),
        Err(refused) => drop((refused.kind(), refused.to_string())),
    }
    let forged = at_once(rules.check(&verifier, &compact, &SIGNING.other, &clock));
    assert!(
        forged.is_err(),
        "a key that signed nothing was taken as the signer"
    );

    let checked = match checked {
        Ok(checked) => checked,
        Err(refused) => return drop((refused.kind(), refused.to_string())),
    };
    assert!(
        screened.is_ok(),
        "the screen refused a token the check takes"
    );
    assert_eq!(checked.issuer(), ISSUER);
    let verified = checked.verified();
    assert_eq!(verified.proof(), ProofKind::Presented);
    let input = compact.rsplit_once('.').map_or("", |(input, _)| input);
    let digest = Hash::Sha256.digest(input.as_bytes());
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(
        verified.id(),
        Some(format!("openid:{hex}").as_str()),
        "a token is named by the SHA-256 of what it signs"
    );
    assert!(
        verified.until().is_some_and(|until| until >= at),
        "a token taken is accepted until now at least"
    );
    if let Some(algorithms) = token.asked.algorithms() {
        assert!(
            algorithms.contains(&Algorithm::Ed25519),
            "a token was taken with an algorithm the rules do not name"
        );
    }
    if let Some(nonce) = &token.asked.nonce {
        assert_eq!(
            claims.get("nonce"),
            Some(&json!(nonce.expose())),
            "a token was taken with another nonce"
        );
    }
    for (name, issued) in [
        ("at_hash", &token.asked.access_token),
        ("c_hash", &token.asked.code),
    ] {
        let Some(issued) = issued else {
            continue;
        };
        match claims.get(name) {
            Some(carried) => assert_eq!(
                carried,
                &json!(half(Hash::Sha512, issued.expose())),
                "a token was taken whose {name} names something else"
            ),
            None => assert!(
                !token.asked.require_hashes,
                "a token was taken without the {name} the rules require"
            ),
        }
    }
    drop((checked.subject(), format!("{checked:?}")));
});

//! `lunarlight_oauth::Token::read`, `Metadata::read`, `Device::read`,
//! `Polling::read`, `Revocation::read` and `ProviderKeys` read any answer
//! without stopping the process, and show no token or code they read; and
//! so do `ProtectedResource::read`, `Introspector` and `AccessTokens`.
//!
//! The first byte picks the status from a few a token endpoint answers
//! with; the rest is the body. A token that is read is printable ASCII, is
//! in the body as it was sent where the body escapes nothing, and is shown
//! by neither the token's `Debug` nor an error's. A refusal's code is a
//! short word of lower-case letters and `_`. Metadata that is read names
//! the issuer it was asked for, and an endpoint it names is `https` or on
//! this machine. A device's codes that are read are not empty, its
//! verification URI is `https` or on this machine, and its `Debug` shows
//! neither code. A polling's wait never shortens, and it gives a token for
//! a success alone. A revocation is read as done for a success alone. A
//! provider's keys are read as [`keys`] says, and what an API reads of a
//! token as [`guarding`] says.
//!
//! The token's `Debug` names each token it withholds and shows the members
//! that are not secret as they are, so a token that is the name of a
//! member, or is in one of those members, is in it without being shown.
//! So it is with a device's codes, and a code with a space, which may be
//! the punctuation between two members, is not looked for.

#![no_main]

use std::future::{Future, ready};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use libfuzzer_sys::fuzz_target;
use lunarlight_crypto::jws::{compact, signing_input};
use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use lunarlight_http::{Headers, Http, HttpError, Request, Response};
use lunarlight_oauth::{
    AccessTokenError, AccessTokens, BearerChallenge, Client, Device, Introspector, Metadata,
    Polling, ProtectedResource, ProviderKeys, Reason, Revocation, Token, TokenForm,
};
use lunarlight_testkit::{StoppedClock, answered};

/// The statuses the first byte picks from.
const STATUSES: [u16; 6] = [200, 201, 400, 401, 429, 503];

/// The issuer the metadata is read for.
const ISSUER: &str = "https://server.example.com";

/// The token's `Debug` with what it shows by right taken out: the members
/// that are not secret, and the `[REDACTED:NAME]` that stands for each
/// token. What is left is its own punctuation and field names, none of them
/// as long as a token the target looks for.
fn withheld(token: &Token) -> String {
    let mut shown = format!("{token:?}");
    let plain = [token.token_type(), token.scope(), token.issued_token_type()];
    for value in plain.into_iter().flatten() {
        shown = shown.replace(&format!("{value:?}"), " ");
    }
    if let Some(lasts) = token.expires_in() {
        shown = shown.replace(&format!("{lasts:?}"), " ");
    }
    for name in ["access_token", "refresh_token", "id_token"] {
        shown = shown.replace(&format!("[REDACTED:{name}]"), " ");
    }
    shown
}

/// The device's `Debug` with what it shows by right taken out: its
/// verification URI and its times, and the `[REDACTED:NAME]` that stands
/// for each code.
fn shown_device(device: &Device) -> String {
    let mut shown = format!("{device:?}");
    let plain = [
        format!("{:?}", device.verification_uri()),
        format!("{:?}", device.expires_in()),
        format!("{:?}", device.interval()),
    ];
    for value in plain {
        shown = shown.replace(&value, " ");
    }
    for name in ["device_code", "user_code", "verification_uri_complete"] {
        shown = shown.replace(&format!("[REDACTED:{name}]"), " ");
    }
    shown
}

/// Metadata of the issuer that says where its keys are.
const METADATA: &str =
    r#"{"issuer":"https://server.example.com","jwks_uri":"https://server.example.com/keys"}"#;

/// The keys asked for: the ids the dictionary writes, and none.
const ASKED: [(Option<&str>, Algorithm); 5] = [
    (Some("one"), Algorithm::Ed25519),
    (Some("one"), Algorithm::RsaPkcs1Sha256),
    (Some("two"), Algorithm::EcdsaP256Sha256),
    (Some(""), Algorithm::Ed25519),
    (None, Algorithm::Ed25519),
];

/// A provider that gives one answer each time, and counts them.
struct Provider {
    answer: Response,
    asked: AtomicUsize,
}

impl Provider {
    fn asked(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}

impl Http for Provider {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.asked.fetch_add(1, Ordering::Relaxed);
        ready(Ok(self.answer.clone().within(request.reads())))
    }
}

/// A provider's keys read from `data`, whose first line is the answer's
/// `Cache-Control` and the rest its body.
///
/// Whatever either says, the provider is asked once at one instant, whoever
/// asks for which key; a key that is given is the one of the id asked for
/// and fits the algorithm asked for; a set that was read is not asked for
/// again before its least time and is once its most has passed; and an
/// answer that gave none is refused alike until the provider may be asked
/// again.
fn keys(data: &[u8]) {
    let line = data.iter().position(|byte| *byte == b'\n');
    let (field, body) = line.map_or((data, &[][..]), |at| (&data[..at], &data[at + 1..]));
    let provider = Provider {
        answer: Response::new(
            200,
            Headers::received_bytes([("Cache-Control", field)]),
            body,
        ),
        asked: AtomicUsize::new(0),
    };
    let metadata = Response::new(200, Headers::new(), METADATA);
    let metadata = Metadata::read(&metadata, ISSUER).expect("the metadata is written as it is");
    let keys = ProviderKeys::new(&metadata).expect("it names where the keys are");
    let clock = StoppedClock::default();

    let ask = |id, algorithm| {
        answered(keys.key(&provider, &clock, id, algorithm)).expect("the provider answers at once")
    };
    let mut unread = None;
    for (id, algorithm) in ASKED {
        match ask(id, algorithm) {
            Ok(set) => {
                let key = set.only().expect("a set of one key");
                assert!(key.fits(algorithm) && key.public().is_some());
                assert!(id.is_none() || key.id() == id);
                assert_eq!(unread, None, "a set that was not read gives no key");
            }
            Err(refused) => match refused.reason() {
                Reason::UnknownKey | Reason::UnfitKey => {
                    assert_eq!(unread, None, "a set that was not read says so");
                }
                reason => {
                    assert!(matches!(reason, Reason::Malformed | Reason::TooLarge));
                    unread = Some(reason);
                }
            },
        }
        assert_eq!(provider.asked(), 1, "one request at one instant");
    }

    // A key of a set that is kept is given with no request until the least
    // time has passed, and never past the most.
    if let Some((id, algorithm)) = ASKED
        .into_iter()
        .find(|(id, algorithm)| ask(*id, *algorithm).is_ok())
    {
        clock.advance(ProviderKeys::LEAST - Duration::from_secs(1));
        assert!(ask(id, algorithm).is_ok());
        assert_eq!(provider.asked(), 1, "kept for less than the least");
        clock.advance(ProviderKeys::MOST);
        assert!(ask(id, algorithm).is_ok());
        assert_eq!(provider.asked(), 2, "kept for more than the most");
    }
}

/// The API whose tokens are read.
const API: &str = "https://api.example";

/// A set of the one key a token of the API's names.
const PUBLISHED: &str = r#"{"keys":[{"kty":"OKP","crv":"Ed25519","kid":"one","x":"11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo"}]}"#;

/// The header of a token of the API's.
const HEADER: &[u8] = br#"{"typ":"at+jwt","alg":"EdDSA","kid":"one"}"#;

/// A verifier every signature holds for, so that what a token claims is
/// what decides.
struct Holds;

impl Verifier for Holds {
    fn verify(
        &self,
        _: Algorithm,
        _: VerifyingKey<'_>,
        _: &[u8],
        _: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Ok(true))
    }
}

/// What an API reads: `response` as its metadata and as an introspection's
/// answer, and its body as the claims of a token signed by a key its issuer
/// publishes, and as a whole token.
///
/// Metadata that is read names the API it was asked for, and issuers that
/// are `https` or on this machine. A token that is taken is for the API, of
/// the issuer where it is a JWT, and has not expired; one that is not is
/// refused by a fault a challenge writes, or was not checked. One of an
/// issuer whose form tells it by its audience is not for its own client. The
/// issuer is asked once for an opaque token, and for a JWT only where all it
/// claims is as it has to be.
fn guarding(response: &Response) {
    let body = response.body.as_deref().unwrap_or_default();
    if let Ok(read) = ProtectedResource::read(response, API) {
        assert_eq!(read.resource(), API);
        for issuer in read.authorization_servers() {
            assert!(issuer.starts_with("https://") || issuer.starts_with("http://"));
        }
    }

    let clock = StoppedClock::default();
    let issuer = Provider {
        answer: response.clone(),
        asked: AtomicUsize::new(0),
    };
    let opaque = Introspector::new("https://server.example.com/introspect", Client::public("a"))
        .expect("the endpoint is https")
        .audience(API);
    let checked = answered(opaque.check(&issuer, &clock, "opaque")).expect("it answers at once");
    assert_eq!(issuer.asked(), 1);
    match checked {
        Ok(token) => {
            assert!((200..300).contains(&response.status));
            assert!(token.audiences().iter().any(|audience| audience == API));
        }
        Err(refused) => told(&refused),
    }

    let metadata = Response::new(200, Headers::new(), METADATA);
    let metadata = Metadata::read(&metadata, ISSUER).expect("the metadata is written as it is");
    let keys = || ProviderKeys::new(&metadata).expect("it names where the keys are");
    let form = TokenForm::plain("azp").told_by_audience();
    let formed = AccessTokens::of_form(keys(), form, API, &[Algorithm::Ed25519])
        .expect("the form tells an ID token apart");
    let signed = AccessTokens::new(keys(), API, &[Algorithm::Ed25519]);
    let claimed = compact(&signing_input(HEADER, body), b"signature");
    let whole = String::from_utf8_lossy(body);
    for (tokens, presented) in [
        (&signed, claimed.as_str()),
        (&signed, &*whole),
        (&formed, claimed.as_str()),
    ] {
        let issuer = Provider {
            answer: Response::new(200, Headers::new(), PUBLISHED),
            asked: AtomicUsize::new(0),
        };
        match answered(tokens.check(&issuer, &clock, &Holds, presented)).expect("at once") {
            Ok(token) => {
                let client = token.client_id().expect("a token names its client");
                let meant = token.audiences().iter().any(|audience| audience == client);
                assert!(!meant || std::ptr::eq(tokens, &signed));
                assert_eq!(token.issuer(), Some(ISSUER));
                assert!(token.audiences().iter().any(|audience| audience == API));
                assert!(token.subject().is_some_and(|subject| !subject.is_empty()));
                assert!(token.expires().is_some() && issuer.asked() == 1);
            }
            Err(refused) => told(&refused),
        }
    }
}

/// That `refused` is written into a challenge, and is an answer of the
/// issuer's that could not be read where it has no fault.
fn told(refused: &AccessTokenError) {
    let header = BearerChallenge::new().refused(refused).header();
    let header = header.expect("a fault is always written");
    assert_eq!(refused.unchecked().is_some(), header == "Bearer");
    let _ = (refused.to_string(), format!("{refused:?}"));
}

fuzz_target!(|data: &[u8]| {
    let Some((first, body)) = data.split_first() else {
        return;
    };
    keys(body);
    let status = STATUSES[usize::from(*first) % STATUSES.len()];
    let mut headers = Headers::new();
    if first & 0x80 != 0 {
        headers.add("Retry-After", "7".into());
    }
    let response = Response::new(status, headers, body);

    guarding(&response);

    match Token::read(response.clone()) {
        Ok(token) => {
            let access = token.access_token().expose();
            assert!((200..300).contains(&status));
            assert!(!access.is_empty());
            assert!(access.bytes().all(|byte| byte.is_ascii_graphic()));
            let text = String::from_utf8_lossy(body);
            if !text.contains('\\') {
                assert!(text.contains(access.as_str()));
            }
            assert!(
                access.len() < 12 || !withheld(&token).contains(access.as_str()),
                "a token is shown"
            );
        }
        Err(error) => {
            if let Some(code) = error.code() {
                assert!(!code.is_empty() && code.len() <= 64);
                assert!(
                    code.bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
                );
            }
            let _ = (error.to_string(), format!("{error:?}"));
        }
    }

    match Device::read(response.clone()) {
        Ok(device) => {
            assert!((200..300).contains(&status));
            assert!(!device.device_code().expose().is_empty());
            assert!(!device.user_code().expose().is_empty());
            let uri = device.verification_uri();
            assert!(uri.starts_with("https://") || uri.starts_with("http://"));
            assert!(!uri.contains('#') && !uri.contains('@'));
            let shown = shown_device(&device);
            for code in [device.device_code(), device.user_code()] {
                let code = code.expose();
                assert!(
                    code.len() < 12 || code.contains(' ') || !shown.contains(code.as_str()),
                    "a code is shown"
                );
            }
        }
        Err(error) => {
            let _ = (error.to_string(), format!("{error:?}"));
        }
    }

    let mut polling = Polling::every(Duration::from_secs(u64::from(*first & 0x0f)));
    let before = polling.interval();
    match polling.read(response.clone()) {
        Ok(Some(_)) => {
            assert!((200..300).contains(&status));
            assert_eq!(polling.interval(), before);
        }
        Ok(None) => assert!(polling.interval() >= before),
        Err(_) => assert_eq!(polling.interval(), before),
    }

    if Revocation::read(response.clone()).is_ok() {
        assert!((200..300).contains(&status));
    }

    if let Ok(metadata) = Metadata::read(&response, ISSUER) {
        assert_eq!(metadata.issuer(), ISSUER);
        for name in ["authorization_endpoint", "token_endpoint", "jwks_uri"] {
            if let Some(url) = metadata.endpoint(name) {
                assert!(url.starts_with("https://") || url.starts_with("http://"));
                assert!(!url.contains('#') && !url.contains('@'));
            }
        }
    }
});

//! A request and an answer signed, and checked, as Standard Webhooks signs
//! and checks a delivery.

use jiff::{SignedDuration, Timestamp};
use lunarlight_clock::Clock;
use lunarlight_crypto::Verifier;
use lunarlight_http::Headers;
use lunarlight_secret::SecretText;
use lunarlight_webhook::vendors::STANDARD_WEBHOOKS;
use lunarlight_webhook::{
    Key, Keys, Outgoing, Scheme, SendingKey, SharedOnly, SignError, Verified, VerifyError, sign,
    verify,
};

use super::Bounds;

/// The most bytes of a request's id. The client draws one of 26; a longer
/// one is no client's, and is not kept in the `Seen`.
pub(super) const MOST_ID_BYTES: usize = 64;

/// Standard Webhooks, with a signed time taken as far from now as `bounds`
/// allow.
fn scheme(bounds: &Bounds) -> Scheme<'static> {
    STANDARD_WEBHOOKS.tolerance(SignedDuration::from_secs(i64::from(bounds.most_seconds())))
}

/// The headers that sign `body` under `key`, for the id `id`, at `at`.
///
/// # Errors
///
/// Where the key or the id cannot sign, which the halves rule out before:
/// the key is read as one when it is handed over, and an id is drawn by the
/// client or checked by the server.
pub(super) async fn signed(
    key: &Key,
    id: &str,
    body: &[u8],
    at: Timestamp,
) -> Result<Headers, SignError> {
    let outgoing = Outgoing::new(body, at).id(id);
    let signed = sign(
        &SharedOnly,
        &STANDARD_WEBHOOKS,
        SendingKey::Shared(key),
        &outgoing,
    )
    .await?;
    let mut headers = Headers::new();
    for (name, value) in signed.headers() {
        headers.add(name.clone(), SecretText::plain(value.clone()));
    }
    Ok(headers)
}

/// The id `headers` and `body` are signed for under one of `keys`, at a
/// time `clock` takes within `bounds`.
///
/// # Errors
///
/// Why they are not, as Standard Webhooks refuses a delivery.
pub(super) async fn checked(
    verifier: &impl Verifier,
    bounds: &Bounds,
    headers: &Headers,
    body: &[u8],
    keys: &Keys,
    clock: &impl Clock,
) -> Result<Verified, VerifyError> {
    let scheme = scheme(bounds);
    verify(verifier, &scheme, headers, body, keys, clock).await
}

/// The id a verified request or answer was signed for, as its sender wrote
/// it: what `Verified::id` gives has the scheme's name in front.
pub(super) fn id_of(verified: &Verified) -> Option<&str> {
    let named = verified.id()?;
    named
        .strip_prefix(STANDARD_WEBHOOKS.name())
        .and_then(|rest| rest.strip_prefix(':'))
}

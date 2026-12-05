//! AWS Signature Version 4, for a `POST` to the root of a service.

use std::fmt::Write as _;

use hmac::{Hmac, KeyInit, Mac};
use jiff::Timestamp;
use lunarlight_http::Request;
use lunarlight_secret::SecretText;
use sha2::{Digest, Sha256};

use crate::table::Credentials;

const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// What a request is signed for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scope<'a> {
    /// The host it is sent to, with its port where that is not the scheme's own.
    pub(crate) host: &'a str,
    /// The region, such as `eu-west-1`.
    pub(crate) region: &'a str,
    /// The service, such as `dynamodb`.
    pub(crate) service: &'a str,
}

/// `request`, signed with `credentials` at `now`, with every header it has.
///
/// The client sends the `Host` that is signed here, as it does for any request to
/// this host.
pub(crate) fn signed(
    request: Request,
    scope: Scope<'_>,
    credentials: &Credentials,
    now: Timestamp,
) -> Request {
    let time = now.strftime("%Y%m%dT%H%M%SZ").to_string();
    let day = time.get(..8).unwrap_or_default();
    let mut request = request.header("X-Amz-Date", SecretText::plain(time.as_str()));
    if let Some(token) = &credentials.session_token {
        let token = SecretText::secret(token.clone());
        request = request.header("X-Amz-Security-Token", token);
    }

    let host = ("host".to_owned(), SecretText::plain(scope.host));
    let mut headers: Vec<(String, SecretText)> = request
        .headers
        .iter()
        .map(|(name, value)| (name.to_ascii_lowercase(), value.clone()))
        .chain([host])
        .collect();
    headers.sort_by(|(one, _), (other, _)| one.cmp(other));
    let names: Vec<&str> = headers.iter().map(|(name, _)| name.as_str()).collect();
    let names = names.join(";");

    // Hashed in parts, so the session token is in no text of its own.
    let mut canonical = Sha256::new_with_prefix("POST\n/\n\n");
    for (name, value) in &headers {
        canonical.update(name);
        canonical.update(":");
        canonical.update(value.expose().as_bytes());
        canonical.update("\n");
    }
    canonical.update(format!(
        "\n{names}\n{}",
        hex(&Sha256::digest(&request.body))
    ));

    let granted = format!("{day}/{}/{}/aws4_request", scope.region, scope.service);
    let to_sign = format!(
        "{ALGORITHM}\n{time}\n{granted}\n{}",
        hex(&canonical.finalize())
    );
    let secret = credentials.secret_access_key.clone();
    let secret = SecretText::plain("AWS4").then_secret(secret).expose();
    let mut key = hmac(secret.as_bytes(), day);
    for part in [scope.region, scope.service, "aws4_request", &to_sign] {
        key = hmac(&key, part);
    }
    request.header(
        "Authorization",
        SecretText::plain(format!("{ALGORITHM} Credential="))
            .then_secret(credentials.access_key_id.clone())
            .then(format!(
                "/{granted}, SignedHeaders={names}, Signature={}",
                hex(&key)
            )),
    )
}

fn hmac(key: &[u8], message: &str) -> Vec<u8> {
    // A key of any length is one.
    <Hmac<Sha256> as KeyInit>::new_from_slice(key)
        .map(|mac| mac.chain_update(message).finalize().into_bytes().to_vec())
        .unwrap_or_default()
}

/// `bytes` in hexadecimal.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

#[cfg(test)]
mod tests {
    use lunarlight_http::Method;
    use lunarlight_secret::Secret;

    use super::*;

    /// The credentials, the requests and the signatures of the test suite AWS
    /// publishes for this version of its signatures.
    fn signature(session_token: Option<&str>, kind: Option<&str>, body: &str) -> String {
        let key = ["wJalrXUtnFEMI", "K7MDENG+bPxRfiCYEXAMPLEKEY"].join("/");
        let credentials = Credentials {
            access_key_id: Secret::new("AKIDEXAMPLE"),
            secret_access_key: Secret::new(key.as_str()),
            session_token: session_token.map(Secret::new),
        };
        let url = SecretText::plain("https://example.amazonaws.com/");
        let mut request = Request::new(Method::Post, url).body(body);
        if let Some(kind) = kind {
            request = request.header("Content-Type", SecretText::plain(kind));
        }
        let scope = Scope {
            host: "example.amazonaws.com",
            region: "us-east-1",
            service: "service",
        };
        let now = "2015-08-30T12:36:00Z".parse().unwrap();
        let signed = signed(request, scope, &credentials, now);
        let shown = format!("{signed:?}");
        for secret in ["AKIDEXAMPLE", &key, session_token.unwrap_or(&key)] {
            assert!(!shown.contains(secret), "{shown}");
        }
        signed
            .headers
            .get("authorization")
            .unwrap()
            .expose()
            .to_string()
    }

    #[test]
    fn a_request_has_the_signature_aws_publishes_for_it() {
        let granted =
            "AWS4-HMAC-SHA256 Credential=AKIDEXAMPLE/20150830/us-east-1/service/aws4_request";
        assert_eq!(
            signature(None, None, ""),
            format!(
                "{granted}, SignedHeaders=host;x-amz-date, Signature=5da7c1a2acd57cee7505fc6676e4e544621c30862966e37dddb68e92efbe5d6b"
            )
        );
        let form = Some("application/x-www-form-urlencoded");
        assert_eq!(
            signature(None, form, "Param1=value1"),
            format!(
                "{granted}, SignedHeaders=content-type;host;x-amz-date, Signature=ff11897932ad3f4e8b18135d722051e5ac45fc38421b1da7b9d196a0fe09473a"
            )
        );
    }

    #[test]
    fn a_session_token_is_signed_with_the_rest() {
        let one = signature(Some("the first token"), None, "");
        let other = signature(Some("another token"), None, "");
        assert!(
            one.contains("SignedHeaders=host;x-amz-date;x-amz-security-token,"),
            "{one}"
        );
        assert_ne!(one, other);
    }
}

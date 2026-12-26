//! The signature of a POST policy: what a form that uploads to S3 carries
//! in place of a signed request.

use jiff::Timestamp;
use lunarlight_http::{Method, Request};
use lunarlight_secret::{Secret, SecretText};

use super::{ALGORITHM, SIGNATURE, Signer, dated, day_of, hmac, signing_key};
use crate::canonical::target;
use crate::error::Error;

impl Signer {
    /// The signature of `policy`, a POST policy in base64, for a form posted
    /// to `url`, under the key of the day `now` is in: the policy's text is
    /// what is signed, as it stands.
    ///
    /// It is what S3 checks a form's `policy` by. [`Upload::form`] writes
    /// both; this is for a caller that writes a policy of its own.
    ///
    /// A key bound to hosts signs a form posted to those hosts alone. As a
    /// presigned URL, the form is free to hand on.
    ///
    /// [`Upload::form`]: crate::s3::Upload::form
    ///
    /// # Errors
    ///
    /// [`Error::Url`] where `url` is not one of a host over HTTP or HTTPS,
    /// and [`Error::Misdirected`], each as [`sign`](Self::sign) refuses one.
    pub fn policy(&self, url: &str, policy: &str, now: Timestamp) -> Result<Secret<String>, Error> {
        target(url)?;
        let posted = Request::new(Method::Post, SecretText::plain(url));
        if self.misdirected(&posted).is_some() {
            return Err(Error::Misdirected);
        }
        let date = dated(now);
        let secret = self.keys.secret_access_key.expose();
        let key = signing_key(secret, day_of(&date), &self.region, &self.service);
        let signature = lunarlight_encoding::encode_hex(&hmac(&key, policy));
        Ok(Secret::named(SIGNATURE, signature))
    }

    /// The fields that tell S3 how a form's policy is signed, in lower case
    /// as the policy names them: the algorithm, the credential, the time
    /// and the session token, where there is one.
    pub(crate) fn fields(&self, now: Timestamp) -> Vec<(&'static str, SecretText)> {
        let date = dated(now);
        let scope = format!("/{}", self.scope(day_of(&date)));
        let credential = handed(&self.keys.access_key_id).and(scope);
        let mut fields = vec![
            ("x-amz-algorithm", SecretText::plain(ALGORITHM)),
            ("x-amz-credential", credential),
            ("x-amz-date", SecretText::plain(date)),
        ];
        if let Some(token) = &self.keys.session_token {
            fields.push(("x-amz-security-token", handed(token)));
        }
        fields
    }
}

/// `secret`, which the signer checked as one a header carries, for whoever is
/// handed the form: bound to no host, as those of a presigned URL are not.
fn handed(secret: &Secret<String>) -> SecretText {
    SecretText::secret(Secret::new(secret.expose().as_str()))
}

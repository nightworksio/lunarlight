//! The client a token is asked for by, and how it proves it is that client.

use lunarlight_http::Authorization;
use lunarlight_secret::{Secret, SecretText};

use crate::error::{Error, Reason};
use crate::form::{Encoding, Form, Secrets};

/// What a client assertion is, to the token endpoint (RFC 7523, section
/// 2.2).
pub const CLIENT_ASSERTION_TYPE: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";

/// How a client proves which it is.
#[derive(Debug, Clone)]
enum Proof {
    /// It does not: a public client, or no client named at all.
    Nothing,
    /// Its secret, in the `Authorization` header (RFC 6749, section
    /// 2.3.1).
    Basic(Secret<String>),
    /// Its secret, in the body beside its id (RFC 6749, section 2.3.1).
    Post(Secret<String>),
    /// A JWT that asserts it (RFC 7523, section 2.2): one it signed, or one
    /// another party issued it, such as the token a CI job is given, which
    /// a federated credential trusts.
    Assertion(Secret<String>),
}

/// The client a token is asked for by: its id, and how it proves it.
///
/// Which proof a service takes is the service's to say, and its metadata
/// lists them as `token_endpoint_auth_methods_supported`. RFC 6749 asks
/// every service to take [`Client::basic`]; many take
/// [`Client::post`] alone.
#[derive(Debug, Clone)]
pub struct Client {
    id: Option<String>,
    proof: Proof,
}

impl Client {
    /// A public client, which has no secret and names itself by `id`
    /// (RFC 6749, section 3.2.1).
    #[must_use]
    pub fn public(id: &str) -> Self {
        Self {
            id: Some(id.to_owned()),
            proof: Proof::Nothing,
        }
    }

    /// No client: the grant proves enough on its own, as a JWT-bearer
    /// grant may (RFC 7523, section 3).
    #[must_use]
    pub const fn unnamed() -> Self {
        Self {
            id: None,
            proof: Proof::Nothing,
        }
    }

    /// The client `id`, sending `secret` in the `Authorization` header as
    /// HTTP Basic (`client_secret_basic`). Each is form-encoded before
    /// they are joined, as RFC 6749 asks in section 2.3.1.
    #[must_use]
    pub fn basic(id: &str, secret: Secret<String>) -> Self {
        Self {
            id: Some(id.to_owned()),
            proof: Proof::Basic(secret),
        }
    }

    /// The client `id`, sending `secret` in the body
    /// (`client_secret_post`).
    #[must_use]
    pub fn post(id: &str, secret: Secret<String>) -> Self {
        Self {
            id: Some(id.to_owned()),
            proof: Proof::Post(secret),
        }
    }

    /// The client `id` where it is named, proving itself by `assertion`, a
    /// JWT (`private_key_jwt`, `client_secret_jwt`, or a token another
    /// party issued it, which a federated credential trusts).
    #[must_use]
    pub fn assertion(id: Option<&str>, assertion: Secret<String>) -> Self {
        Self {
            id: id.map(str::to_owned),
            proof: Proof::Assertion(assertion),
        }
    }

    /// Its id, where it names one.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The parameters it adds to a token request's body.
    pub(crate) fn form(&self) -> Result<Form, Error> {
        let mut form = Form::default();
        if let (Some(id), false) = (&self.id, matches!(self.proof, Proof::Basic(_))) {
            form.plain("client_id", id)?;
        }
        match &self.proof {
            Proof::Nothing | Proof::Basic(_) => {}
            Proof::Post(secret) => form.secret("client_secret", secret)?,
            Proof::Assertion(assertion) => {
                form.plain("client_assertion_type", CLIENT_ASSERTION_TYPE)?;
                form.secret("client_assertion", assertion)?;
            }
        }
        Ok(form)
    }

    /// The `Authorization` header it sends, where it sends one, its id and
    /// its secret each written in `encoding`, as the body is, and its secret
    /// left empty where `secrets` says.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where its id is empty, its secret is empty and
    /// sent, or HTTP Basic cannot carry them: a client that proves itself so
    /// never asks without its proof.
    pub(crate) fn authorization(
        &self,
        encoding: Encoding,
        secrets: Secrets,
    ) -> Result<Option<SecretText>, Error> {
        let (Some(id), Proof::Basic(held)) = (&self.id, &self.proof) else {
            return Ok(None);
        };
        let secret = match secrets {
            Secrets::Sent => held.expose().as_str(),
            Secrets::Emptied => "",
        };
        if id.is_empty() || (secrets == Secrets::Sent && secret.is_empty()) {
            return Err(Error::new(Reason::Setting));
        }
        // RFC 6749, section 2.3.1: the id and the secret are each
        // form-encoded first, so neither holds a `:` or a control character
        // by the time HTTP Basic carries them, and the writer writes them.
        // Were the writer to refuse them all the same, the request is
        // refused here rather than sent without the client's proof. The
        // encoded secret is derived from the client's, so the header is
        // bound to the hosts the secret is.
        let password: Secret<String> = held.derived(encoding.encoded(secret));
        Authorization::basic_header(&encoding.encoded(id), &password)
            .map(Some)
            .ok_or(Error::new(Reason::Setting))
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    fn secret(text: &str) -> Secret<String> {
        Secret::new(text.to_owned())
    }

    #[test]
    fn basic_credentials_are_the_form_encoded_id_and_secret_in_base64() {
        // RFC 6749, section 4.4.2: the client s6BhdRkqt3 and its secret.
        let client = Client::basic("s6BhdRkqt3", secret("gX1fBat3bV"));
        assert_eq!(
            client
                .authorization(Encoding::Form, Secrets::Sent)
                .unwrap()
                .unwrap()
                .expose()
                .as_str(),
            "Basic czZCaGRSa3F0MzpnWDFmQmF0M2JW"
        );
        assert_eq!(client.form().unwrap().written(Encoding::Form), "");
        let encoded = Client::basic("a:b", secret("c d"));
        assert_eq!(
            encoded
                .authorization(Encoding::Form, Secrets::Sent)
                .unwrap()
                .unwrap()
                .expose()
                .as_str(),
            format!("Basic {}", STANDARD.encode("a%3Ab:c+d"))
        );
        // Written with RFC 3986's unreserved characters where the body is.
        assert_eq!(
            encoded
                .authorization(Encoding::Unreserved, Secrets::Sent)
                .unwrap()
                .unwrap()
                .expose()
                .as_str(),
            format!("Basic {}", STANDARD.encode("a%3Ab:c%20d"))
        );
        // A control character is carried too, encoded: none is dropped.
        let controlled = Client::basic("a\tb", secret("c\r\nd\u{7f}"));
        assert_eq!(
            controlled
                .authorization(Encoding::Form, Secrets::Sent)
                .unwrap()
                .unwrap()
                .expose()
                .as_str(),
            format!("Basic {}", STANDARD.encode("a%09b:c%0D%0Ad%7F"))
        );
    }

    #[test]
    fn every_other_proof_is_in_the_body() {
        assert_eq!(
            Client::public("app")
                .form()
                .unwrap()
                .written(Encoding::Form),
            "client_id=app"
        );
        assert_eq!(
            Client::unnamed().form().unwrap().written(Encoding::Form),
            ""
        );
        assert_eq!(
            Client::post("app", secret("s"))
                .form()
                .unwrap()
                .written(Encoding::Form),
            "client_id=app&client_secret=s"
        );
        assert_eq!(
            Client::assertion(Some("app"), secret("eyJ.e.s"))
                .form()
                .unwrap()
                .written(Encoding::Form),
            "client_id=app&client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer&client_assertion=eyJ.e.s"
        );
        assert_eq!(
            Client::assertion(None, secret("eyJ.e.s"))
                .form()
                .unwrap()
                .written(Encoding::Form),
            "client_assertion_type=urn%3Aietf%3Aparams%3Aoauth%3Aclient-assertion-type%3Ajwt-bearer&client_assertion=eyJ.e.s"
        );
        for client in [
            Client::public("app"),
            Client::unnamed(),
            Client::post("app", secret("s")),
        ] {
            assert_eq!(
                client.authorization(Encoding::Form, Secrets::Sent),
                Ok(None)
            );
        }
    }

    #[test]
    fn a_client_is_named_by_its_id_and_never_shown_by_its_secret() {
        let client = Client::post("app", secret("hunter2"));
        assert_eq!(client.id(), Some("app"));
        assert_eq!(Client::unnamed().id(), None);
        assert!(!format!("{client:?}").contains("hunter2"));
    }

    #[test]
    fn an_empty_id_or_secret_cannot_be_sent() {
        assert!(Client::public("").form().is_err());
        for client in [
            Client::post("app", secret("")),
            Client::assertion(None, secret("")),
        ] {
            let form = client.form().unwrap();
            assert_eq!(
                form.with(Secrets::Sent).err(),
                Some(Error::new(Reason::Setting))
            );
        }
        for client in [
            Client::basic("", secret("s")),
            Client::basic("app", secret("")),
        ] {
            assert_eq!(
                client.authorization(Encoding::Form, Secrets::Sent),
                Err(Error::new(Reason::Setting))
            );
        }
    }

    #[test]
    fn a_secret_left_empty_for_a_preview_is_written_so_and_an_id_is_never() {
        let shown = |client: &Client| {
            client
                .authorization(Encoding::Form, Secrets::Emptied)
                .map(|header| header.map(|value| value.expose().to_string()))
        };
        let written = format!("Basic {}", STANDARD.encode("a%3Ab:"));
        for given in ["s", ""] {
            assert_eq!(
                shown(&Client::basic("a:b", secret(given))),
                Ok(Some(written.clone()))
            );
        }
        assert_eq!(
            shown(&Client::basic("", secret("s"))),
            Err(Error::new(Reason::Setting))
        );
        assert_eq!(shown(&Client::post("app", secret("s"))), Ok(None));
    }
}

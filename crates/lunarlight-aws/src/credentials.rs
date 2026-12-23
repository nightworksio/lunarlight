//! What a request is signed with.

use lunarlight_secret::{Bound, BoundError, Secret, SecretError, Secrets};

/// The variable naming the access key's id, as the AWS SDKs read it.
pub const ACCESS_KEY_ID: &str = "AWS_ACCESS_KEY_ID";
/// The variable naming the secret access key.
pub const SECRET_ACCESS_KEY: &str = "AWS_SECRET_ACCESS_KEY";
/// The variable naming a session token, where the credentials are temporary.
pub const SESSION_TOKEN: &str = "AWS_SESSION_TOKEN";

/// What requests are signed with.
///
/// Every part is a [`Secret`], so nothing that prints these prints a value.
/// The id is one too: it is half of what a request is signed with, and it
/// names the account it belongs to.
///
/// Temporary credentials expire. A signer made with the next ones goes on
/// where this one stopped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    /// The id of the access key.
    pub access_key_id: Secret<String>,
    /// The secret of the access key.
    pub secret_access_key: Secret<String>,
    /// The session token, where the credentials are temporary.
    pub session_token: Option<Secret<String>>,
}

impl Credentials {
    /// The access key `access_key_id` with its secret, `secret_access_key`,
    /// and no session token.
    #[must_use]
    pub const fn new(access_key_id: Secret<String>, secret_access_key: Secret<String>) -> Self {
        Self {
            access_key_id,
            secret_access_key,
            session_token: None,
        }
    }

    /// The same credentials, temporary ones, with their session token.
    #[must_use]
    pub fn with_session_token(self, session_token: Secret<String>) -> Self {
        Self {
            session_token: Some(session_token),
            ..self
        }
    }

    /// The same credentials, each of them bound to `hosts`, the hosts of
    /// the service they are for, such as `dynamodb.eu-west-1.amazonaws.com`:
    /// a [`Signer`](crate::Signer) made with them signs for those hosts
    /// alone, and the id and the session token travel to no other. Bound
    /// where they are read, an endpoint a setting writes elsewhere is sent
    /// nothing of them.
    ///
    /// # Errors
    ///
    /// Where an entry of `hosts` is no host name or address on its own, as
    /// [`BoundError`] says.
    pub fn only_to<S: AsRef<str>>(
        self,
        hosts: impl IntoIterator<Item = S>,
    ) -> Result<Self, BoundError> {
        let bound = Bound::new(hosts)?;
        Ok(Self {
            access_key_id: self.access_key_id.bound_to(bound.clone()),
            secret_access_key: self.secret_access_key.bound_to(bound.clone()),
            session_token: self
                .session_token
                .map(|token| token.bound_to(bound.clone())),
        })
    }

    /// The credentials `secrets` holds under the names the AWS SDKs read:
    /// [`ACCESS_KEY_ID`], [`SECRET_ACCESS_KEY`] and, where they are
    /// temporary, [`SESSION_TOKEN`].
    ///
    /// # Errors
    ///
    /// When the id or the secret cannot be read, or the session token is
    /// there and cannot be read. A token that is missing is no error:
    /// long-lived keys have none.
    pub async fn read<S: Secrets + ?Sized>(secrets: &S) -> Result<Self, SecretError> {
        let access_key_id = secrets.get(ACCESS_KEY_ID).await?;
        let secret_access_key = secrets.get(SECRET_ACCESS_KEY).await?;
        let credentials = Self::new(access_key_id, secret_access_key);
        match secrets.get(SESSION_TOKEN).await {
            Ok(token) => Ok(credentials.with_session_token(token)),
            Err(SecretError::Missing { .. }) => Ok(credentials),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::{FakeSecrets, answered};

    use super::*;

    #[test]
    fn credentials_are_made_with_a_token_or_without() {
        let made = Credentials::new(Secret::new("id"), Secret::new("key"));
        assert_eq!(made.access_key_id.expose(), "id");
        assert_eq!(made.secret_access_key.expose(), "key");
        assert_eq!(made.session_token, None);
        let token = made.with_session_token(Secret::new("token"));
        assert_eq!(token.access_key_id.expose(), "id");
        assert_eq!(token.secret_access_key.expose(), "key");
        assert_eq!(token.session_token, Some(Secret::new("token")));
    }

    #[test]
    fn credentials_are_read_by_the_names_the_sdks_read() {
        let keys = FakeSecrets::default()
            .with("AWS_ACCESS_KEY_ID", "the id")
            .with("AWS_SECRET_ACCESS_KEY", "the secret");
        let long_lived = Credentials::new(
            Secret::named("AWS_ACCESS_KEY_ID", "the id"),
            Secret::named("AWS_SECRET_ACCESS_KEY", "the secret"),
        );
        let read = answered(Credentials::read(&keys)).unwrap();
        assert_eq!(read, Ok(long_lived.clone()));
        let temporary = keys.clone().with("AWS_SESSION_TOKEN", "the token");
        let read = answered(Credentials::read(&temporary)).unwrap();
        let tokened =
            long_lived.with_session_token(Secret::named("AWS_SESSION_TOKEN", "the token"));
        assert_eq!(read, Ok(tokened));
    }

    #[test]
    fn a_credential_that_cannot_be_read_is_said() {
        let missing = |name: &str| SecretError::Missing {
            name: name.to_owned(),
        };
        let none = FakeSecrets::default();
        let read = answered(Credentials::read(&none)).unwrap();
        assert_eq!(read, Err(missing("AWS_ACCESS_KEY_ID")));
        let id = FakeSecrets::default().with("AWS_ACCESS_KEY_ID", "the id");
        let read = answered(Credentials::read(&id)).unwrap();
        assert_eq!(read, Err(missing("AWS_SECRET_ACCESS_KEY")));
        let away = SecretError::Unreadable {
            name: "AWS_SESSION_TOKEN".to_owned(),
            path: "/run/secrets/AWS_SESSION_TOKEN".to_owned(),
            reason: "permission denied".to_owned(),
        };
        let unreadable = id
            .with("AWS_SECRET_ACCESS_KEY", "the secret")
            .failing(away.clone());
        let read = answered(Credentials::read(&unreadable)).unwrap();
        assert_eq!(read, Err(away));
    }

    #[test]
    fn nothing_prints_a_credential() {
        let credentials = Credentials::new(Secret::new("the id"), Secret::new("the secret"))
            .with_session_token(Secret::new("the token"));
        let shown = format!("{credentials:?}");
        assert_eq!(
            shown,
            "Credentials { access_key_id: [REDACTED], secret_access_key: [REDACTED], session_token: Some([REDACTED]) }"
        );
    }

    /// Each of the three is bound, and a host that is none binds nothing.
    #[test]
    fn credentials_are_bound_to_the_hosts_of_their_service_each_of_them() {
        let bound = Bound::new(["dynamodb.eu-west-1.amazonaws.com"]).unwrap();
        let keys = Credentials::new(Secret::new("id"), Secret::new("key"));
        let long_lived = keys.clone().only_to(["DynamoDB.eu-west-1.amazonaws.com."]);
        let long_lived = long_lived.unwrap();
        assert_eq!(long_lived.access_key_id.bound(), Some(&bound));
        assert_eq!(long_lived.secret_access_key.bound(), Some(&bound));
        assert_eq!(long_lived.session_token, None);
        assert_eq!(long_lived.access_key_id.expose(), "id");

        let temporary = keys.clone().with_session_token(Secret::new("token"));
        let temporary = temporary
            .only_to(["dynamodb.eu-west-1.amazonaws.com"])
            .unwrap();
        let token = temporary.session_token.unwrap();
        assert_eq!(token.bound(), Some(&bound));
        assert_eq!(token.expose(), "token");

        let refused = keys.only_to(["https://dynamodb.eu-west-1.amazonaws.com"]);
        assert_eq!(refused.unwrap_err().kind(), "not_a_host");
    }
}

//! How Auth0 writes the access tokens of an API.

use crate::token_form::TokenForm;

/// How Auth0 writes the access tokens of an API whose token profile is
/// Auth0's own, the default, for
/// [`AccessTokens::with_form`](crate::AccessTokens::with_form)
/// (<https://auth0.com/docs/secure/tokens/access-tokens/access-token-profiles>).
///
/// The `typ` is `JWT`, the client is in `azp`, the scopes are in `scope`,
/// and a token has no id. An API that is set to the RFC 9068 profile (the
/// same page) needs no form, and its tokens are refused with this one.
///
/// **What tells one from an ID token** is its audience: an access token
/// names the API's identifier in `aud`, and an ID token the client it was
/// given to
/// (<https://auth0.com/docs/secure/tokens/id-tokens/id-token-structure>). So
/// a token is refused that names its own client in `aud`, and one that names
/// no client in `azp`, as an ID token does not. An action of a tenant writes
/// neither claim, which are both restricted
/// (<https://auth0.com/docs/secure/tokens/json-web-tokens/create-custom-claims>).
///
/// The issuer ends in a `/`, as `https://example.auth0.com/` does. The
/// permissions of a user are in `scope` where the API has its access control
/// on
/// (<https://auth0.com/docs/get-started/apis/enable-role-based-access-control-for-apis>);
/// the list `permissions` it may add is not read.
#[must_use]
pub fn token_form() -> TokenForm {
    TokenForm::plain("azp").without_id().told_by_audience()
}

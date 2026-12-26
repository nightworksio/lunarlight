//! How Okta writes the access tokens of a custom authorization server.

use crate::address::parted;
use crate::error::{Error, Reason};
use crate::token_form::TokenForm;

/// What the path of a custom authorization server's issuer begins with,
/// before the server's id
/// (<https://developer.okta.com/docs/concepts/auth-servers/>).
const SERVERS: &str = "/oauth2/";

/// How the custom authorization server `issuer` writes its access tokens,
/// for [`AccessTokens::with_form`](crate::AccessTokens::with_form)
/// (<https://developer.okta.com/docs/api/openapi/okta-oauth/guides/overview/>).
///
/// The header has no `typ`. The client is in `cid`, the token's id in `jti`,
/// and the scopes in `scp`, a list.
///
/// **What tells one from an ID token** is `cid`, which Okta lists for an
/// access token and not for an ID token (the same page). An API's audience
/// is one its server is given, `api://default` say, and an ID token's is the
/// client's id.
///
/// `issuer` is `https://{domain}/oauth2/{id}`, whose id is `default` for the
/// server an organization begins with. The organization's own server, whose
/// issuer is the domain alone, is refused: its tokens are for Okta to check
/// and nobody else
/// (<https://developer.okta.com/docs/concepts/auth-servers/>).
///
/// # Errors
///
/// [`Reason::Setting`] where `issuer` is no custom authorization server's.
pub fn token_form(issuer: &str) -> Result<TokenForm, Error> {
    let (_, path) = parted(issuer);
    if path
        .strip_prefix(SERVERS)
        .is_none_or(|id| id.is_empty() || id.contains('/'))
    {
        return Err(Error::new(Reason::Setting));
    }
    Ok(TokenForm::plain("cid")
        .scopes_listed_in("scp")
        .told_by_claim("cid")
        .of_issuer(issuer))
}

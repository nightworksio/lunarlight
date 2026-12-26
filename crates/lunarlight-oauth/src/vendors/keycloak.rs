//! How Keycloak writes the access tokens of a realm.

use crate::token_form::TokenForm;

/// How a Keycloak realm writes its access tokens, for
/// [`AccessTokens::with_form`](crate::AccessTokens::with_form).
///
/// The `typ` of the header is `JWT`, or `at+jwt` for a client whose setting
/// for the header's type says so; either is taken, since the claims are the
/// same. The client is in `azp`, the token's id in `jti`, the scopes in
/// `scope`, and the realm's roles in the `roles` of `realm_access`
/// (<https://www.keycloak.org/docs/latest/server_admin/#_oidc_token_role_mappings>).
/// The roles of an API that is a client of its own, `notes-api` say, are
/// read in their place with
/// `roles_in(&["resource_access", "notes-api", "roles"])`.
///
/// **What tells one from an ID token** is the claim `typ`, beside the
/// header's: `Bearer` in an access token and `ID` in an ID token
/// (<https://github.com/keycloak/keycloak/blob/main/core/src/main/java/org/keycloak/util/TokenUtil.java>).
/// The server sets it, and no mapper of a realm can
/// (<https://github.com/keycloak/keycloak/blob/main/services/src/main/java/org/keycloak/protocol/oidc/mappers/OIDCAttributeMapperHelper.java>).
/// The audience does not tell them apart, as Keycloak names an API by a
/// client's id, nor does `azp`, which both have.
///
/// Three things a realm is set up with:
///
/// - A token names the API in its `aud` only where an audience is mapped
///   for it
///   (<https://www.keycloak.org/docs/latest/server_admin/#audience-support>).
///   Without one every token is refused, as it is not meant for the API.
/// - The `sub` comes with the client scope `basic`, since Keycloak 25
///   (<https://www.keycloak.org/docs/latest/upgrading/#migrating-to-25-0-0>).
///   A token without one is refused.
/// - The mapper `Nonce backwards compatible` writes a sign-in's `nonce` into
///   access tokens, as Keycloak did before 25 (the same page), and each is
///   then refused as an ID token would be.
#[must_use]
pub fn token_form() -> TokenForm {
    TokenForm::plain("azp")
        .roles_in(&["realm_access", "roles"])
        .told_by_text("typ", "Bearer")
}

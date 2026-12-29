# The `oauth` vendors vectors

The addresses `lunarlight_oauth::vendors` names, the tenant check it makes,
and the forms it reads access tokens in, held in every language. The shapes of `input` and `expect` are
written at the head of `crates/lunarlight-oauth/tests/vectors.rs`, with the
rest of `oauth`'s. The cases run where the `vendors` feature is on.

Each address is the vendor's, as its own documentation gives it. Where a
vendor changes one, its page is the source of truth, and the vectors and
every implementation follow it together.

## Microsoft identity platform

| What | Where Microsoft documents it |
|------|------------------------------|
| The sign-in host of each cloud: public, Azure Government (GCC High, and DoD), and China operated by 21Vianet | [National clouds](https://learn.microsoft.com/en-us/entra/identity-platform/authentication-national-cloud); [Microsoft Graph national cloud deployments](https://learn.microsoft.com/en-us/graph/deployments) |
| The Microsoft Graph host of each cloud, which differs between GCC High and DoD | [Microsoft Graph national cloud deployments](https://learn.microsoft.com/en-us/graph/deployments) |
| The audience a federated identity credential expects, per cloud | [Configure an app to trust an external identity provider](https://learn.microsoft.com/en-us/entra/workload-id/workload-identity-federation-create-trust) |
| The v2.0 token and authorization endpoints, with the tenant in the path | [OAuth 2.0 authorization code flow](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow); [OAuth 2.0 client credentials flow](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow) |
| The discovery document's address, and the tenant values: an id, a domain, `common`, `organizations`, `consumers` | [OpenID Connect on the Microsoft identity platform](https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc) |
| The issuer a tenant's documents and tokens name, `{host}/{tenant id}/v2.0`, and `{tenantid}` for `common` and `organizations` | [Access token claims reference](https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference) (`iss`); [ID token claims reference](https://learn.microsoft.com/en-us/entra/identity-platform/id-token-claims-reference) (`iss`); [OpenID Connect on the Microsoft identity platform](https://learn.microsoft.com/en-us/entra/identity-platform/v2-protocols-oidc) |
| China's issuer host, `login.partner.microsoftonline.cn`, which is not its sign-in host | [National clouds](https://learn.microsoft.com/en-us/entra/identity-platform/authentication-national-cloud), which gives it as the cloud's endpoint |
| An app's own sign-in under one tenant, and a resource named by its `/.default` scope | [OAuth 2.0 client credentials flow](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow) |

Each cloud's issuer host was also read from its live discovery documents on
2026-12-07, at `{login}/common/v2.0/.well-known/openid-configuration` and
the same for `organizations`. The public cloud names
`https://login.microsoftonline.com/{tenantid}/v2.0`. Azure Government, which
GCC High and DoD share, names
`https://login.microsoftonline.us/{tenantid}/v2.0`.

China names `https://login.partner.microsoftonline.cn/{tenantid}/v2.0`,
whether the document is served from `login.chinacloudapi.cn` or from that
host, while its token endpoint stays on the host it was asked at. In the
public cloud, a tenant's document asked for by its id and by one of its
domains both name the tenant's id, and the `consumers` document names the id
of the tenant of personal accounts.

So an issuer is known beforehand only for a tenant named by its id, and is
`null` for the others.

A tenant is refused unless it is one of those values. A domain is checked
as `http`'s `HostName` reads a host name (the `http` vectors under
`host/`), with two labels or more and no root's dot. The refused cases are
each a way a tenant could name another path of the host, or no tenant.

## Google

| What | Where Google documents it |
|------|---------------------------|
| The token endpoint, for a refresh token, a code and a service account's assertion | [Using OAuth 2.0 for web server applications](https://developers.google.com/identity/protocols/oauth2/web-server); [Using OAuth 2.0 for server to server applications](https://developers.google.com/identity/protocols/oauth2/service-account) |
| An assertion lasting an hour at most, and a token an hour | [Using OAuth 2.0 for server to server applications](https://developers.google.com/identity/protocols/oauth2/service-account) |
| The issuer, its discovery document, and the two issuers an ID token names | [OpenID Connect](https://developers.google.com/identity/openid-connect/openid-connect) |
| The security token service and a workload identity provider's audience | [Security Token Service API: `token`](https://cloud.google.com/iam/docs/reference/sts/rest/v1/TopLevel/token) |

## Forges

| What | Where the forge documents it |
|------|------------------------------|
| GitHub's authorization and token endpoints, PKCE by `S256` alone, the client's secret as a parameter, JSON where `Accept` asks for it, and a token of eight hours where the app's expire | [Authorizing OAuth apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps); [Generating a user access token for a GitHub App](https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-user-access-token-for-a-github-app) |
| GitHub's OAuth issuing no ID token, though it publishes a discovery document | [GitHub authentication discovery endpoints](https://docs.github.com/en/apps/github-authentication-discovery-endpoints) |
| GitLab's endpoints, PKCE by `S256`, the client's secret as a parameter or in Basic, and a token of two hours with a refresh token | [OAuth 2.0 identity provider API](https://docs.gitlab.com/api/oauth2/) |
| GitLab's discovery document, and an installation below a path | [GitLab as an OpenID Connect identity provider](https://docs.gitlab.com/integration/openid_connect_provider/); [Install GitLab under a relative URL](https://docs.gitlab.com/install/relative_url/) |
| GitHub's device flow, asked at `/login/device/code` | [Authorizing OAuth apps](https://docs.github.com/en/apps/oauth-apps/building-oauth-apps/authorizing-oauth-apps#device-flow) |
| GitLab's device authorization, revocation and token information endpoints, and what the last answers | [OAuth 2.0 identity provider API](https://docs.gitlab.com/api/oauth2/) |
| Forgejo's endpoints, PKCE, its discovery document, and a token of an hour | [OAuth2 provider](https://forgejo.org/docs/latest/user/oauth2-provider/); [Configuration cheat sheet](https://forgejo.org/docs/latest/admin/config-cheat-sheet/), `ROOT_URL` and the section `oauth2` |

The issuers were also read from the live discovery documents of GitLab.com
and Codeberg on 2026-12-26: each names its own root, with no `/` at the end,
and lists `S256`.

A base is held to `https` alone, as an instance's sign-in is reached from a
person's browser. One of GitHub's has no path, since a GitHub Enterprise
Server has a host of its own.

## Access tokens

`access/` has, for each vendor that does not write its access tokens as RFC
9068 does by default, a token of the shape its documentation shows, and an ID
token of the same issuer, which is refused. Each was read on 2026-12-26.

| What | Where the vendor documents it |
|------|-------------------------------|
| Keycloak's header type, `JWT` unless a client's setting makes it `at+jwt` | [`DefaultTokenManager`](https://github.com/keycloak/keycloak/blob/main/services/src/main/java/org/keycloak/jose/jws/DefaultTokenManager.java) |
| Keycloak's claim `typ`, `Bearer`, `ID` or `Refresh`, and the claims of each token, `azp` in both | [`TokenUtil`](https://github.com/keycloak/keycloak/blob/main/core/src/main/java/org/keycloak/util/TokenUtil.java); [`TokenManager`](https://github.com/keycloak/keycloak/blob/main/services/src/main/java/org/keycloak/protocol/oidc/TokenManager.java) |
| That no mapper of a realm writes `typ`, and that one may write `azp` and `aud` | [`OIDCAttributeMapperHelper`](https://github.com/keycloak/keycloak/blob/main/services/src/main/java/org/keycloak/protocol/oidc/mappers/OIDCAttributeMapperHelper.java) |
| Keycloak's audience, which a realm maps, and its roles | [Audience support](https://www.keycloak.org/docs/latest/server_admin/#audience-support); [Role mappings in the token](https://www.keycloak.org/docs/latest/server_admin/#_oidc_token_role_mappings) |
| Keycloak's `sub` by the scope `basic`, and `nonce` in an ID token alone, both since 25 | [Migrating to 25.0.0](https://www.keycloak.org/docs/latest/upgrading/#migrating-to-25-0-0) |
| Microsoft's `typ`, `azp`, `azpacr`, `uti`, `scp`, `roles` and `aud` | [Access token claims reference](https://learn.microsoft.com/en-us/entra/identity-platform/access-token-claims-reference) |
| The claims of Microsoft's ID tokens, with neither `azpacr` nor `scp` among them | [ID token claims reference](https://learn.microsoft.com/en-us/entra/identity-platform/id-token-claims-reference) |
| That no policy of a tenant writes `azpacr` or `scp` | [Claims customization](https://learn.microsoft.com/en-us/entra/identity-platform/reference-claims-customization) |
| Microsoft's two versions of tokens, an issuer for each tenant, and that others cannot check a token for Microsoft Graph | [Access tokens](https://learn.microsoft.com/en-us/entra/identity-platform/access-tokens) |
| Microsoft Graph's id as an application | [Grant or revoke API permissions programmatically](https://learn.microsoft.com/en-us/graph/permissions-grant-via-msgraph) |
| Auth0's two token profiles, its own the default, with `azp` and no `jti` | [Access token profiles](https://auth0.com/docs/secure/tokens/access-tokens/access-token-profiles) |
| The claims of Auth0's ID tokens, whose `aud` is the client | [ID token structure](https://auth0.com/docs/secure/tokens/id-tokens/id-token-structure) |
| That no action of a tenant writes `azp` or `aud` | [Create custom claims](https://auth0.com/docs/secure/tokens/json-web-tokens/create-custom-claims) |
| Okta's access and ID tokens: a header with no `typ`, and `cid` and the list `scp` in an access token alone | [OAuth 2.0 and OpenID Connect overview](https://developer.okta.com/docs/api/openapi/okta-oauth/guides/overview/); [Customize tokens](https://developer.okta.com/docs/guides/customize-tokens-returned-from-okta/main/) |
| That the tokens of an organization's own server are for Okta alone to check | [Authorization servers](https://developer.okta.com/docs/concepts/auth-servers/) |

The tenants, the provider's resource name, the instances and the domains in
the cases are made up for them.

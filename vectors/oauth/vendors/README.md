# The `oauth` vendors vectors

The addresses `lunarlight_oauth::vendors` names, and the tenant check it
makes, held in every language. The shapes of `input` and `expect` are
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

The tenants, the provider's resource name and the domains in the cases are
made up for them.

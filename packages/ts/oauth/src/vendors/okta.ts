// How Okta writes the access tokens of a custom authorization server.

import { parted } from '../address.ts';
import { Failure } from '../failure.ts';
import { TokenForm } from '../token-form.ts';

/**
 * How the custom authorization server `issuer` writes its access tokens, for `AccessTokens`
 * (<https://developer.okta.com/docs/api/openapi/okta-oauth/guides/overview/>).
 *
 * The header has no `typ`. The client is in `cid`, the token's id in `jti`, and the scopes in `scp`, a
 * list.
 *
 * **What tells one from an ID token** is `cid`, which Okta lists for an access token and not for an ID
 * token (the same page). An API's audience is one its server is given, `api://default` say, and an ID
 * token's is the client's id.
 *
 * `issuer` is `https://{domain}/oauth2/{id}`, whose id is `default` for the server an organization
 * begins with. The organization's own server, whose issuer is the domain alone, is refused as
 * `bad_setting`, as anything else that is no custom authorization server's is: its tokens are for Okta
 * to check and nobody else (<https://developer.okta.com/docs/concepts/auth-servers/>).
 */
export function tokenForm(issuer: string): TokenForm {
    if (!/^\/oauth2\/[^/]+$/.test(parted(issuer)[1])) {
        throw new Failure('bad_setting');
    }
    return TokenForm.plain('cid', [{ claim: 'cid' }], { scopes: 'scp', listed: true, issuer });
}

<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

/** The types of token a token exchange names (RFC 8693, section 3). */
final class TokenType
{
    /** An OAuth 2.0 access token. */
    public const string ACCESS_TOKEN = 'urn:ietf:params:oauth:token-type:access_token';

    /** An OAuth 2.0 refresh token. */
    public const string REFRESH_TOKEN = 'urn:ietf:params:oauth:token-type:refresh_token';

    /** An OpenID Connect ID token. */
    public const string ID_TOKEN = 'urn:ietf:params:oauth:token-type:id_token';

    /** A SAML 1.1 assertion, in base64url. */
    public const string SAML1 = 'urn:ietf:params:oauth:token-type:saml1';

    /** A SAML 2.0 assertion, in base64url. */
    public const string SAML2 = 'urn:ietf:params:oauth:token-type:saml2';

    /** A JWT, such as the token a CI job is given for a federated credential. */
    public const string JWT = 'urn:ietf:params:oauth:token-type:jwt';
}

<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Vendors;

use Lunarlight\OAuth\Vendors\Microsoft\Cloud;
use SensitiveParameter;

/**
 * The Microsoft identity platform (Microsoft Entra ID): what its scopes are written as. Its clouds
 * and their endpoints are {@see Cloud}, and the tenant a sign-in is made under a
 * {@see Microsoft\Tenant}.
 *
 * The resource a token is for is named in its scope, as the resource's address and `/.default`,
 * and not by RFC 8707's `resource` parameter
 * (<https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-client-creds-grant-flow>,
 * the `scope` parameter).
 */
final class Microsoft
{
    /**
     * The scope of a token for `resource`, such as {@see Cloud::graph()}: its address without a
     * `/` at its end, and `/.default`, which asks for every permission the app was granted on it.
     */
    public static function defaultScope(#[SensitiveParameter] string $resource): string
    {
        return rtrim($resource, '/') . '/.default';
    }
}

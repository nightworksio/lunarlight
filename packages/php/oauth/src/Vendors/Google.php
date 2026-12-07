<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Vendors;

use Lunarlight\OAuth\Metadata;
use SensitiveParameter;

/**
 * Google's OAuth 2.0 service: where every token is asked for, who it says issues its tokens, and
 * how long it lets a token and an assertion last.
 *
 * Its discovery document is published at {@see Google::ISSUER} and names it as it was asked, so
 * {@see Metadata::read()} reads it as any other
 * (<https://developers.google.com/identity/openid-connect/openid-connect>, "Discovery document").
 */
final class Google
{
    /**
     * Where every Google token is asked for: a refresh token exchanged, a code redeemed, and a
     * service account's assertion presented
     * (<https://developers.google.com/identity/protocols/oauth2/web-server>, "Refreshing an access
     * token"; <https://developers.google.com/identity/protocols/oauth2/service-account>, whose
     * assertion's `aud` is "always" this URL).
     */
    public const string TOKEN_URL = 'https://oauth2.googleapis.com/token';

    /** The issuer Google's discovery document names, and the one its ID tokens name most often. */
    public const string ISSUER = 'https://accounts.google.com';

    /**
     * Every issuer a Google ID token may name: {@see Google::ISSUER}, and the same without its
     * scheme, which Google writes too, so a check that takes only one refuses tokens Google issued
     * (<https://developers.google.com/identity/openid-connect/openid-connect>, "Validating an ID
     * token").
     */
    public const array ID_TOKEN_ISSUERS = [self::ISSUER, 'accounts.google.com'];

    /**
     * How long a token lasts, and the longest an assertion may, in seconds: "a maximum of 1 hour
     * after the issued time" (the service account page above), which is the lifetime an
     * assertion for Google is given.
     */
    public const int LIFETIME = 3600;

    /**
     * Google's security token service, where a token from another issuer, such as a CI job's, is
     * exchanged (RFC 8693) for a federated one by Workload Identity Federation
     * (<https://cloud.google.com/iam/docs/reference/sts/rest/v1/TopLevel/token>).
     */
    public const string STS_TOKEN_URL = 'https://sts.googleapis.com/v1/token';

    /**
     * The audience a token exchange at {@see Google::STS_TOKEN_URL} names for the workload identity
     * provider `provider`, given by its full resource name,
     * `projects/…/locations/global/workloadIdentityPools/…/providers/…`. It is the provider's name
     * after `//iam.googleapis.com/`, which is no URL, as the same page gives it.
     */
    public static function workloadAudience(#[SensitiveParameter] string $provider): string
    {
        return "//iam.googleapis.com/{$provider}";
    }
}

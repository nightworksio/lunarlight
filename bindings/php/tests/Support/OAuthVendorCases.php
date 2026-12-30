<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Closure;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\TokenForm;
use Lunarlight\OAuth\Vendors;
use Lunarlight\OAuth\WellKnown;
use Lunarlight\Secret\Secret;
use RuntimeException;

/**
 * The cases of `vectors/oauth/vendors/`: the services under `Vendors\`. OAuthVectorsTest answers
 * each by it, with the helpers it shares with the other families.
 */
trait OAuthVendorCases
{
    /**
     * What a case of `vendors/`, whose directories below it are `parts`, makes of `input`.
     *
     * @param list<string> $parts
     * @return Closure(): mixed
     */
    private static function vendors(array $parts, Input $input): Closure
    {
        [$vendor, $kind, $part] = $parts;

        return match ("{$vendor}/{$kind}") {
            'microsoft/scope' => self::of(Vendors\Microsoft::defaultScope(...), $input->text('resource')),
            'microsoft/tenant' => self::tenant($input->text('tenant')),
            'microsoft/endpoints' => self::microsoft($input->text('cloud'), $input->text('tenant')),
            'google/table' => self::google(...),
            'google/audience' => self::of(Vendors\Google::workloadAudience(...), $input->text('provider')),
            'forge/endpoints' => self::forge($input->text('forge'), $input->maybe('base')),
            'forge/info' => $part === 'request'
                ? self::tokenInfoRequest($input)
                : self::tokenInfo(self::response($input)),
            default => $vendor === 'access'
                ? self::access($input, self::vendorForm($input))
                : throw new RuntimeException("no kind of case vendors/{$vendor}/{$kind}"),
        };
    }

    /**
     * What `made` makes of `given`, when it is asked.
     *
     * @param Closure(string): mixed $made
     * @return Closure(): mixed
     */
    private static function of(Closure $made, string $given): Closure
    {
        return static fn(): mixed => $made($given);
    }

    /** @return Closure(): array<string, mixed> */
    private static function tenant(string $text): Closure
    {
        return static function () use ($text): array {
            $tenant = new Vendors\Tenant($text);

            return ['kind' => $tenant->kind->value, 'one' => $tenant->one];
        };
    }

    /** @return Closure(): array<string, ?string> */
    private static function microsoft(string $cloud, string $tenant): Closure
    {
        return static function () use ($cloud, $tenant): array {
            [$cloud, $tenant] = [Vendors\Cloud::from($cloud), new Vendors\Tenant($tenant)];

            return [
                'login' => Vendors\Microsoft::login($cloud),
                'graph' => Vendors\Microsoft::graph($cloud),
                'federation_audience' => Vendors\Microsoft::federationAudience($cloud),
                'token' => Vendors\Microsoft::tokenUrl($cloud, $tenant),
                'authorize' => Vendors\Microsoft::authorizeUrl($cloud, $tenant),
                'openid_configuration' => Vendors\Microsoft::openidConfiguration($cloud, $tenant),
                'issuer' => Vendors\Microsoft::issuer($cloud, $tenant),
            ];
        };
    }

    /** @return array<string, mixed> */
    private static function google(): array
    {
        return [
            'token_url' => Vendors\Google::TOKEN_URL,
            'issuer' => Vendors\Google::ISSUER,
            'id_token_issuers' => Vendors\Google::idTokenIssuers(),
            'lifetime' => Vendors\Google::LIFETIME,
            'sts_token_url' => Vendors\Google::STS_TOKEN_URL,
            'openid_configuration' => WellKnown::OpenIdConfiguration->url(Vendors\Google::ISSUER),
        ];
    }

    /** @return Closure(): array<string, ?string> */
    private static function forge(string $forge, ?string $base): Closure
    {
        return static function () use ($forge, $base): array {
            $forge = Vendors\Forge::from($forge);
            $instance = $base === null ? Vendors\Instance::public($forge) : Vendors\Instance::at($forge, $base);

            return [
                'base' => $instance->base,
                'authorize' => $instance->authorizeUrl,
                'token' => $instance->tokenUrl,
                'issuer' => $instance->issuer,
                'device' => $instance->deviceAuthorizationUrl,
                'revocation' => $instance->revocationUrl,
                'token_info' => $instance->tokenInfoUrl,
            ];
        };
    }

    /** @return Closure(): array<string, mixed> */
    private static function tokenInfoRequest(Input $input): Closure
    {
        [$endpoint, $token] = [$input->text('endpoint'), $input->text('token')];

        return static fn(): array => self::sent(
            Vendors\TokenInfo::request($endpoint, Secret::of($token)),
            false,
            false,
        );
    }

    /** @return Closure(): array<string, mixed> */
    private static function tokenInfo(Response $answer): Closure
    {
        return static fn(): array => self::failing(static function () use ($answer): array {
            $info = Vendors\TokenInfo::read($answer);

            return [
                'owner' => $info->owner,
                'scopes' => $info->scopes,
                'expires_in' => $info->expiresIn,
                'application' => $info->application,
                'created' => $info->created?->format('Y-m-d\TH:i:s\Z'),
            ];
        });
    }

    /**
     * The form of the vendor `input` names, for its first issuer.
     *
     * @return Closure(): TokenForm
     */
    private static function vendorForm(Input $input): Closure
    {
        $vendor = $input->text('vendor');
        $issuer = $input->texts('issuers')[0] ?? '';
        [$cloud, $tenant] = $vendor === 'microsoft' ? [$input->text('cloud'), $input->text('tenant')] : ['', ''];

        return static fn(): TokenForm => match ($vendor) {
            'keycloak' => Vendors\Keycloak::tokenForm(),
            'auth0' => Vendors\Auth0::tokenForm(),
            'okta' => Vendors\Okta::tokenForm($issuer),
            'microsoft' => Vendors\Microsoft::tokenForm(Vendors\Cloud::from($cloud), new Vendors\Tenant($tenant)),
            default => throw new RuntimeException('no such vendor'),
        };
    }
}

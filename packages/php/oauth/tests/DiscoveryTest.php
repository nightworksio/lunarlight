<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Tests;

use Closure;
use Lunarlight\Http\Response;
use Lunarlight\OAuth\Failure;
use Lunarlight\OAuth\Metadata;
use Lunarlight\OAuth\Token;
use Lunarlight\OAuth\WellKnown;
use PHPUnit\Framework\TestCase;

final class DiscoveryTest extends TestCase
{
    private const string ISSUER = 'https://i.example';

    /** The kind of the failure `made` throws, or null where it throws none. */
    private static function kind(Closure $made): ?string
    {
        try {
            $made();
        } catch (Failure $failed) {
            return $failed->kind;
        }

        return null;
    }

    /** @param array<string, mixed> $members */
    private static function answered(array $members): Response
    {
        return new Response(200, [], json_encode($members, JSON_THROW_ON_ERROR | JSON_UNESCAPED_SLASHES));
    }

    public function testMetadataIsPublishedAfterTheIssuerOrBetweenItsHostAndItsPath(): void
    {
        $open = WellKnown::OpenIdConfiguration;
        $server = WellKnown::OAuthAuthorizationServer;
        self::assertSame('https://i.example/t/.well-known/openid-configuration', $open->url('https://i.example/t/'));
        self::assertSame(
            'https://i.example/.well-known/oauth-authorization-server/t',
            $server->url('https://i.example/t'),
        );
        self::assertSame('https://i.example/.well-known/oauth-authorization-server', $server->url('https://i.example'));
        self::assertSame(
            'https://i.example/.well-known/oauth-authorization-server',
            $server->url('https://i.example/'),
        );
        self::assertSame('bad_url', self::kind(static fn() => $open->url('https://i.example/?a')));
        self::assertSame('bad_url', self::kind(static fn() => $open->url('http://i.example')));
        self::assertSame(
            'http://i.example/.well-known/openid-configuration',
            $open->urlAllowingHttp('http://i.example'),
        );
    }

    public function testMetadataIsAskedForWithAGet(): void
    {
        $request = WellKnown::OpenIdConfiguration->request(self::ISSUER);
        self::assertSame(
            ['GET', 'https://i.example/.well-known/openid-configuration', null, Token::MOST_ANSWER_BYTES],
            [$request->method, $request->url->expose(), $request->body(), $request->mostBytes],
        );
        self::assertSame([['Accept', 'application/json']], array_map(
            static fn(array $header): array => [$header[0], $header[1]->expose()],
            $request->headers,
        ));
        self::assertSame(
            'http://i.example/.well-known/openid-configuration',
            WellKnown::OpenIdConfiguration->requestAllowingHttp('http://i.example')->url->expose(),
        );
        self::assertSame(
            'bad_url',
            self::kind(static fn() => WellKnown::OpenIdConfiguration->request('http://i.example')),
        );
    }

    public function testMetadataIsReadForTheIssuerAsked(): void
    {
        $metadata = Metadata::read(self::answered([
            'issuer' => self::ISSUER,
            'authorization_endpoint' => self::ISSUER . '/authorize',
            'token_endpoint' => self::ISSUER . '/token',
            'jwks_uri' => self::ISSUER . '/keys',
            'code_challenge_methods_supported' => ['plain', 'S256'],
            'scopes_supported' => null,
            'authorization_response_iss_parameter_supported' => true,
            'other' => ['deep' => [1]],
        ]), self::ISSUER);
        self::assertSame(self::ISSUER, $metadata->issuer);
        self::assertSame(self::ISSUER . '/authorize', $metadata->authorizationEndpoint());
        self::assertSame(self::ISSUER . '/token', $metadata->tokenEndpoint());
        self::assertSame(self::ISSUER . '/keys', $metadata->jwksUri());
        self::assertNull($metadata->endpoint('userinfo_endpoint'));
        self::assertSame(['plain', 'S256'], $metadata->supported('code_challenge_methods_supported'));
        self::assertNull($metadata->supported('scopes_supported'));
        self::assertSame([true, true], [$metadata->pkce(), $metadata->issParameter]);
        self::assertCount(9, Metadata::ENDPOINTS);
        self::assertCount(9, Metadata::LISTS);
    }

    public function testMetadataSaysNothingItWasNotTold(): void
    {
        $bare = Metadata::read(self::answered(['issuer' => self::ISSUER]), self::ISSUER);
        self::assertSame([false, false, null], [$bare->pkce(), $bare->issParameter, $bare->tokenEndpoint()]);
        $plain = Metadata::read(
            self::answered(['issuer' => self::ISSUER, 'code_challenge_methods_supported' => ['plain']]),
            self::ISSUER,
        );
        self::assertFalse($plain->pkce());
    }

    /** @param array<string, mixed> $members */
    private static function refusal(array $members): ?string
    {
        return self::kind(static fn() => Metadata::read(self::answered($members), self::ISSUER));
    }

    public function testMetadataIsRefusedWhereItIsNotWhatWasAsked(): void
    {
        self::assertSame('wrong_issuer', self::refusal(['issuer' => self::ISSUER . '/']));
        self::assertSame('wrong_issuer', self::refusal(['other' => 1]));
        self::assertSame('malformed', self::refusal([]));
        self::assertSame('malformed', self::refusal(['issuer' => 1]));
        self::assertSame(
            'bad_url',
            self::refusal(['issuer' => self::ISSUER, 'token_endpoint' => 'http://i.example/token']),
        );
        self::assertSame('malformed', self::refusal(['issuer' => self::ISSUER, 'token_endpoint' => 1]));
        self::assertSame('malformed', self::refusal(['issuer' => self::ISSUER, 'scopes_supported' => 'openid']));
        self::assertSame('malformed', self::refusal(['issuer' => self::ISSUER, 'scopes_supported' => ['openid', 1]]));
        self::assertSame(
            'malformed',
            self::refusal(['issuer' => self::ISSUER, 'authorization_response_iss_parameter_supported' => 'yes']),
        );
        self::assertSame('refused', self::kind(static fn() => Metadata::read(new Response(404, [], ''), self::ISSUER)));
    }

    public function testMetadataTakesPlainHttpElsewhereOnlyWhereAllowed(): void
    {
        $plain = 'http://i.example';
        $body = self::answered(['issuer' => $plain, 'token_endpoint' => "{$plain}/token"]);
        self::assertSame('bad_url', self::kind(static fn() => Metadata::read($body, $plain)));
        self::assertSame("{$plain}/token", Metadata::readAllowingHttp($body, $plain)->tokenEndpoint());
    }
}

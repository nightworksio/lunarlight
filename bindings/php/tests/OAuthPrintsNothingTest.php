<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Error;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Crypto\Algorithm;
use Lunarlight\Http\Method;
use Lunarlight\Http\Response;
use Lunarlight\OAuth;
use Lunarlight\OAuth\Vendors;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Tests\Support\Shown;
use Lunarlight\Tests\Support\Scripted;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionMethod;

/**
 * Nothing a class of `Lunarlight\OAuth\` holds can be printed (AGENTS.md rule 3), as each other
 * component's test holds its own: each made, printed every way PHP prints an object and refused by
 * `serialize`. What no printing may show is a client's secret, a token, a code, a PKCE verifier, a
 * state and what a provider said of a refusal. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class OAuthPrintsNothingTest extends TestCase
{
    /** A client's secret. */
    private const string SECRET = 'cs-' . 'n0t-a-real-one';

    /** An access token, a refresh token or one presented to an API. */
    private const string TOKEN = 'at-' . 'n0t-a-real-one';

    /** An authorization code, a device code or a user code. */
    private const string CODE = 'code-' . 'n0t-a-real-one';

    /** A PKCE verifier, of RFC 7636's 43 characters at the least. */
    private const string VERIFIER = 'verifier-' . 'n0t-a-real-one-n0t-a-real-one-n0t-a-real-one';

    /** A state, which a browser's callback hands back. */
    private const string STATE = 'state-' . 'n0t-a-real-one';

    /** What a provider said of a refusal, which may repeat what the client sent. */
    private const string WORDS = 'words-' . 'n0t-a-real-one';

    /** Where the opaque tokens here are asked after. */
    private const string INTROSPECTED = 'https://id.example/introspect';

    /** The classes only the extension makes. */
    private const array MADE_BY_IT = [
        OAuth\Client::class, OAuth\Grant::class, OAuth\Preview::class, OAuth\Token::class, OAuth\Device::class,
        OAuth\Metadata::class, OAuth\TokenForm::class, OAuth\AccessToken::class, Vendors\Instance::class,
        Vendors\TokenInfo::class,
    ];

    /**
     * Every class of oauth the extension registers, as each other component's `made()` lists its
     * own.
     *
     * @return array<class-string, non-empty-list<(Closure(): object)|Shown|string|null>>
     */
    public static function made(): array
    {
        $held = [self::SECRET, self::TOKEN, self::CODE, self::VERIFIER, self::STATE, self::WORDS];

        return [
            OAuth\OAuthError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => OAuth\Token::read(new Response(
                    400,
                    null,
                    '{"error":"invalid_grant","error_description":"' . self::WORDS . '"}',
                ))),
                ...$held,
            ],
            OAuth\Refused::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => self::introspector()->check(
                    self::introspecting('{"active":false}'),
                    Secret::of(self::TOKEN),
                    self::clock(),
                )),
                ...$held,
            ],
            OAuth\Client::class => [static fn(): object => self::client(), ...$held],
            OAuth\TokenType::class => [null, ...$held],
            OAuth\Exchange::class => [
                static fn(): object => new OAuth\Exchange(Secret::of(self::TOKEN), OAuth\TokenType::ACCESS_TOKEN)
                    ->actor(Secret::of(self::CODE), OAuth\TokenType::JWT),
                ...$held,
            ],
            OAuth\Grant::class => [static fn(): object => self::grant(), ...$held],
            OAuth\Preview::class => [
                static fn(): object => self::grant()->preview('https://id.example/token', self::client()),
                ...$held,
            ],
            OAuth\Token::class => [static fn(): object => self::token(), ...$held],
            OAuth\Held::class => [static fn(): object => self::held(), ...$held],
            OAuth\Assertion::class => [
                static fn(): object => new OAuth\Assertion(
                    'app',
                    'app',
                    'https://id.example/token',
                    new DateTimeImmutable('2026-01-01T00:00:00Z'),
                    300,
                ),
                ...$held,
            ],
            OAuth\Verifier::class => [static fn(): object => self::verifier(), ...$held],
            OAuth\State::class => [static fn(): object => self::state(), ...$held],
            OAuth\Authorization::class => [
                static fn(): object => new OAuth\Authorization('app', self::state(), self::verifier()),
                ...$held,
            ],
            OAuth\DeviceAuthorization::class => [
                static fn(): object => new OAuth\DeviceAuthorization()->scope('notes'),
                ...$held,
            ],
            OAuth\Device::class => [static fn(): object => self::device(), ...$held],
            OAuth\Polling::class => [static fn(): object => new OAuth\Polling(5), ...$held],
            OAuth\Revocation::class => [
                static fn(): object => new OAuth\Revocation(Secret::of(self::TOKEN)),
                ...$held,
            ],
            OAuth\Metadata::class => [static fn(): object => self::metadata(), ...$held],
            OAuth\ProviderKeys::class => [static fn(): object => self::keys(), ...$held],
            OAuth\ProviderMetadata::class => [
                static fn(): object => new OAuth\ProviderMetadata('https://id.example'),
                new Shown('https://id.example'),
            ],
            OAuth\TokenForm::class => [static fn(): object => OAuth\TokenForm::plain('azp'), ...$held],
            OAuth\AccessTokens::class => [
                static fn(): object => new OAuth\AccessTokens(
                    self::keys(),
                    'https://api.example',
                    [Algorithm::Ed25519],
                ),
                ...$held,
            ],
            OAuth\AccessToken::class => [static fn(): object => self::accessToken(), ...$held],
            OAuth\Introspector::class => [static fn(): object => self::introspector(), ...$held],
            OAuth\ProtectedResource::class => [
                static fn(): object => new OAuth\ProtectedResource('https://api.example'),
                new Shown('https://api.example'),
            ],
            OAuth\BearerChallenge::class => [
                static fn(): object => new OAuth\BearerChallenge()->realm('notes'),
                ...$held,
            ],
            Vendors\Tenant::class => [static fn(): object => new Vendors\Tenant('common'), new Shown('common')],
            Vendors\Microsoft::class => [null, ...$held],
            Vendors\Google::class => [null, ...$held],
            Vendors\Keycloak::class => [null, ...$held],
            Vendors\Auth0::class => [null, ...$held],
            Vendors\Okta::class => [null, ...$held],
            Vendors\Instance::class => [
                static fn(): object => Vendors\Instance::public(Vendors\Forge::GitLab),
                ...$held,
            ],
            Vendors\TokenInfo::class => [
                static fn(): object => Vendors\TokenInfo::read(new Response(
                    200,
                    null,
                    '{"resource_owner_id":1,"scope":["api"],"expires_in":7200,"application":{"uid":"app"},'
                        . '"created_at":1575890427}',
                )),
                ...$held,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, Shown|string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }

    /** What leaves through a method is there, so what no printing shows was held all along. */
    public function testWhatIsHeldLeavesThroughItsMethods(): void
    {
        $request = self::grant()->request('https://id.example/token', self::client());
        $body = $request->payload()->expose();
        foreach ([self::TOKEN, self::SECRET] as $held) {
            self::assertStringContainsString($held, $body);
        }
        $token = self::token();
        self::assertSame(
            [self::TOKEN, self::CODE],
            [$token->accessToken()->expose(), $token->refreshToken()?->expose()],
        );
        self::assertSame(self::TOKEN, self::held()->current(self::clock())?->expose());
        self::assertSame(self::VERIFIER, self::verifier()->secret()->expose());
        self::assertSame(self::STATE, self::state()->secret()->expose());
        $device = self::device();
        self::assertSame([self::CODE, self::CODE], [$device->deviceCode()->expose(), $device->userCode()->expose()]);
    }

    /** A provider's words are never a refusal's, which an application may log or show. */
    public function testARefusalNamesNoWordsOfTheProvider(): void
    {
        $refused = Printing::thrown(static fn(): mixed => OAuth\Token::read(new Response(
            400,
            null,
            '{"error":"invalid_grant","error_description":"' . self::WORDS . '"}',
        )));
        self::assertInstanceOf(OAuth\OAuthError::class, $refused);
        self::assertSame(['refused', 'invalid_grant'], [$refused->kind(), $refused->code]);
        self::assertStringNotContainsString(self::WORDS, $refused->getMessage());
    }

    public function testOnlyTheExtensionMakesWhatItHandsOut(): void
    {
        foreach (self::MADE_BY_IT as $class) {
            $made = self::made()[$class][0];
            self::assertInstanceOf(Closure::class, $made);
            $constructor = new ReflectionMethod($class, '__construct');
            self::assertTrue($constructor->isPrivate(), $class);
            $refused = Printing::thrown(static fn(): mixed => $constructor->invoke($made()));
            self::assertSame(
                [Error::class, 'the object is not made: only the extension makes one'],
                [$refused::class, $refused->getMessage()],
                $class,
            );
        }
    }

    /** What holds a credential, written into a text by mistake, fails there. */
    public function testWhatHoldsASecretHasNoString(): void
    {
        foreach (
            [
                OAuth\Client::class, OAuth\Exchange::class, OAuth\Grant::class, OAuth\Token::class, OAuth\Held::class,
                OAuth\Verifier::class, OAuth\State::class, OAuth\Authorization::class, OAuth\Device::class,
                OAuth\Revocation::class, OAuth\Introspector::class,
            ] as $class
        ) {
            self::assertFalse(new ReflectionClass($class)->hasMethod('__toString'), $class);
        }
    }

    private static function clock(): StoppedClock
    {
        return new StoppedClock(new DateTimeImmutable('2026-01-01T00:00:00Z'));
    }

    /** A confidential client, whose secret is sent in the form. */
    private static function client(): OAuth\Client
    {
        return OAuth\Client::post('app', Secret::of(self::SECRET));
    }

    /** A grant of the refresh token, with the secret a provider asks for beside it. */
    private static function grant(): OAuth\Grant
    {
        return OAuth\Grant::refresh(Secret::of(self::TOKEN))->withSecret('client_assertion', Secret::of(self::CODE));
    }

    /** A token, with its refresh token. */
    private static function token(): OAuth\Token
    {
        $answer = '{"access_token":"' . self::TOKEN . '","token_type":"Bearer","expires_in":3600,'
            . '"refresh_token":"' . self::CODE . '"}';

        return OAuth\Token::read(new Response(200, null, $answer));
    }

    /** The token, held. */
    private static function held(): OAuth\Held
    {
        $held = new OAuth\Held();
        $held->keep(self::token(), self::clock());

        return $held;
    }

    private static function verifier(): OAuth\Verifier
    {
        return new OAuth\Verifier(Secret::of(self::VERIFIER));
    }

    private static function state(): OAuth\State
    {
        return new OAuth\State(Secret::of(self::STATE));
    }

    /** A device's codes, its user code in the URI it may be sent to. */
    private static function device(): OAuth\Device
    {
        $answer = '{"device_code":"' . self::CODE . '","user_code":"' . self::CODE . '",'
            . '"verification_uri":"https://id.example/device",'
            . '"verification_uri_complete":"https://id.example/device?user_code=' . self::CODE . '",'
            . '"expires_in":600}';

        return OAuth\Device::read(new Response(200, null, $answer));
    }

    private static function metadata(): OAuth\Metadata
    {
        $document = '{"issuer":"https://id.example","jwks_uri":"https://id.example/keys"}';

        return OAuth\Metadata::read(new Response(200, null, $document), 'https://id.example');
    }

    private static function keys(): OAuth\ProviderKeys
    {
        return new OAuth\ProviderKeys(self::metadata());
    }

    /** An API that asks after its opaque tokens with the secret of its own client. */
    private static function introspector(): OAuth\Introspector
    {
        return new OAuth\Introspector(self::INTROSPECTED, OAuth\Client::basic('notes-api', Secret::of(self::SECRET)));
    }

    /** An issuer that answers `said` once to the introspection of a token. */
    private static function introspecting(string $said): Scripted
    {
        return Scripted::answering(Method::Post, self::INTROSPECTED, new Response(200, null, $said));
    }

    /** The token presented, as its issuer says it is. */
    private static function accessToken(): OAuth\AccessToken
    {
        return self::introspector()->check(
            self::introspecting('{"active":true,"sub":"u1"}'),
            Secret::of(self::TOKEN),
            self::clock(),
        );
    }
}

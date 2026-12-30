<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Http;
use Lunarlight\OAuth;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * No refusal of `Lunarlight\OAuth\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class OAuthNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a PKCE verifier too short to be one' => [
                static fn(): mixed => new OAuth\Verifier(Secret::of(self::SECRET)),
            ],
            'a state that is no text of a URL' => [
                static fn(): mixed => new OAuth\State(Secret::of(self::SECRET . "\n")),
            ],
            'a callback of another state, carrying a code' => [
                static fn(): mixed => OAuth\Authorization::callback(
                    'https://app.example/back?code=' . self::SECRET . '&state=theirs',
                    new OAuth\State(Secret::of('ours')),
                ),
            ],
            'a refresh token that is not UTF-8' => [
                static fn(): mixed => OAuth\Grant::refresh(Secret::of(self::SECRET . "\xFF")),
            ],
            'an answer of a token that is no JSON, holding one' => [
                static fn(): mixed => OAuth\Token::read(
                    new Http\Response(200, null, '{"access_token":"' . self::SECRET . '"'),
                ),
            ],
            'a token presented that is no JWT' => [
                static fn(): mixed => new OAuth\ProviderKeys(OAuth\Metadata::read(
                    new Http\Response(200, null, '{"issuer":"https://id.example","jwks_uri":"https://id.example/k"}'),
                    'https://id.example',
                ))->keyOf(
                    static fn(): never => throw new RuntimeException('nobody is asked'),
                    Secret::of(self::SECRET),
                ),
            ],
            'an opaque token of no prefix the issuer writes' => [
                static fn(): mixed => new OAuth\Introspector(
                    'https://id.example/introspect',
                    OAuth\Client::basic('notes-api', Secret::of('s3cr3t')),
                )->prefix('tok_')->check(
                    static fn(): never => throw new RuntimeException('nobody is asked'),
                    Secret::of(self::SECRET),
                ),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}

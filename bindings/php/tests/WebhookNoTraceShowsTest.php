<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Refusing;
use Lunarlight\Webhook\IdTokenRules;
use Lunarlight\Webhook\Jwks;
use Lunarlight\Webhook\PrivateKey;
use Lunarlight\Webhook\Reason;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Verifier;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;

/**
 * No refusal of `Lunarlight\Webhook\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class WebhookNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a vendor there is not' => [static fn(): mixed => new Verifier('nobody', self::SECRET)],
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'a key that is no key' => [static fn(): mixed => new Verifier('stripe', self::SECRET, [self::SECRET])],
            'a body without its headers' => [
                static fn(): mixed => new Verifier('stripe', self::SECRET)->verify([], self::SECRET),
            ],
            'keys that are no JSON' => [static fn(): mixed => Jwks::read('{"keys": "' . self::SECRET . '"')],
            'a refusal of the store that failed' => [
                static fn(): mixed => throw new Refused(Reason::Unkept, previous: new RuntimeException(self::SECRET)),
            ],
            'a key that is no PEM' => [static fn(): mixed => new PrivateKey(self::SECRET)],
            'a token that is no token' => [
                static fn(): mixed => self::rules(['https://issuer.example.test'], ['audience'])->screen(self::SECRET),
            ],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }

    /**
     * The rules of a token of `issuers` for `audiences`, signed by RSA, which ask nothing else.
     *
     * @param list<string> $issuers
     * @param list<string> $audiences
     */
    private static function rules(array $issuers, array $audiences): IdTokenRules
    {
        return new IdTokenRules($issuers, $audiences, null, null, ['RS256'], [], []);
    }
}

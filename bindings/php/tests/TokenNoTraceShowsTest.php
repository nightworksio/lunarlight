<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Crypto;
use Lunarlight\Secret\Secret;
use Lunarlight\Tests\Support\Refusing;
use Lunarlight\Token;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Token\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class TokenNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a token no key reads' => [
                static fn(): mixed => new Token\Keys()->read(Secret::of(self::SECRET), new Token\Expect('invite')),
            ],
            'a code typed that is no code' => [
                static fn(): mixed => new Token\Codes(new Crypto\SharedKey(random_bytes(32)))
                    ->kept('sign-in', 'ada', Secret::of(self::SECRET)),
            ],
            'an app\'s secret that is no base32' => [static fn(): mixed => Token\Totp::fromBase32(self::SECRET)],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}

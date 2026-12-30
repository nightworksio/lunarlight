<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Secret\Bound;
use Lunarlight\Secret\Secret;
use Lunarlight\Secret\SecretText;
use Lunarlight\Secret\Withholder;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * No refusal of `Lunarlight\Secret\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class SecretNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a text that is not UTF-8' => [static fn(): mixed => new SecretText([self::SECRET, "\xFF"])],
            'a host that is a URL with a login' => [
                static fn(): mixed => Secret::of(self::SECRET)->onlyTo(['https://u:' . self::SECRET . '@api.example/']),
            ],
            'a host of no string' => [
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                static fn(): mixed => new Bound([self::SECRET, 7]),
            ],
            'a host of a binding that is no host' => [static fn(): mixed => Bound::of([self::SECRET . '/'])],
            'a known secret of no Secret' => [
                static fn(): mixed => SecretText::withoutSecrets(
                    self::SECRET,
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    [self::SECRET],
                    static fn(): string => '',
                ),
            ],
            'a stand-in that answers no text' => [
                static fn(): mixed => SecretText::withoutSecrets(
                    self::SECRET,
                    [Secret::of(self::SECRET)],
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    static fn(): int => 7,
                ),
            ],
            'a count below zero' => [static fn(): mixed => Withholder::standard()->excerpt(self::SECRET, -1)],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('refusals')]
    public function testNoTraceShowsWhatItWasHanded(Closure $refused): void
    {
        Refusing::showsNothing($refused, self::SECRET, self::SHOWN);
    }
}

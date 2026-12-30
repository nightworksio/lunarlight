<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Merge;
use Lunarlight\Tests\Support\Refusing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use stdClass;

/**
 * No refusal of `Lunarlight\Merge\` shows a credential it was handed (AGENTS.md rule 3): neither
 * its message, nor its trace, nor the arguments of the extension's frames in it, as
 * {@see Refusing::showsNothing()} reads them. The credentials here are made up, and spelled in two
 * halves so that no scanner reads them as real ones.
 */
final class MergeNoTraceShowsTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no refusal may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /** @return array<string, array{Closure(): mixed}> */
    public static function refusals(): array
    {
        return [
            'a text of too many lines' => [
                static fn(): mixed => Merge\TextMerge::of(
                    self::SECRET . "\n" . self::SECRET,
                    self::SECRET,
                    self::SECRET,
                    new Merge\Limits()->lines(1),
                ),
            ],
            'a value of a map that is none' => [
                static fn(): mixed => Merge\Keyed::merge(
                    [self::SECRET => self::SECRET],
                    [self::SECRET => new stdClass()],
                    [self::SECRET => [self::SECRET]],
                ),
            ],
            'a digest that is no string' => [
                static fn(): mixed => Merge\Keyed::digested(
                    [self::SECRET => self::SECRET],
                    [self::SECRET => self::SECRET],
                    [self::SECRET => self::SECRET],
                    // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                    [self::SECRET => 1],
                    [self::SECRET => self::SECRET],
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

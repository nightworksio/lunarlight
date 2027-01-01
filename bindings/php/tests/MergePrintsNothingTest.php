<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Merge;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Merge\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class MergePrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Merge\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // What a map or a text holds is behind a method, a key among it
            Merge\MergeError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => Merge\TextMerge::of(
                        '',
                        self::SECRET . "\n" . self::SECRET,
                        '',
                        new Merge\Limits()->lines(1),
                    ),
                ),
                self::SHOWN,
            ],
            Merge\Limits::class => [static fn(): object => new Merge\Limits()],
            Merge\Keyed::class => [null, self::SHOWN],
            Merge\Merged::class => [
                static fn(): object => Merge\Keyed::merge(
                    [],
                    [self::SECRET => self::SECRET],
                    ['other' => [self::SECRET]],
                ),
                self::SHOWN,
            ],
            Merge\Conflict::class => [
                static fn(): object => Merge\Keyed::merge(
                    [self::SECRET => self::SECRET . '0'],
                    [self::SECRET => self::SECRET . '1'],
                    [self::SECRET => self::SECRET . '2'],
                )->conflicts()[0],
                self::SHOWN,
            ],
            Merge\TextMerge::class => [
                static fn(): object => Merge\TextMerge::of(self::SECRET, self::SECRET . '1', self::SECRET . '2'),
                self::SHOWN,
            ],
            Merge\Hunk::class => [
                static fn(): object => Merge\TextMerge::of(
                    self::SECRET,
                    self::SECRET . '1',
                    self::SECRET . '2',
                )->hunks()[0],
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }
}

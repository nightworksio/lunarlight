<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Glob\Candidate;
use Lunarlight\Glob\Capture;
use Lunarlight\Glob\Captures;
use Lunarlight\Glob\Glob;
use Lunarlight\Glob\GlobError;
use Lunarlight\Glob\Limits as GlobLimits;
use Lunarlight\Glob\Options as GlobOptions;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Glob\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class GlobPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Glob\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            // A glob may be written with any text, which it shows by `__toString()` alone; what
            // it took of a path names a file, never a secret
            GlobLimits::class => [static fn(): object => new GlobLimits(), self::SHOWN],
            GlobOptions::class => [static fn(): object => new GlobOptions(), self::SHOWN],
            Glob::class => [static fn(): object => new Glob('docs/' . self::SECRET . '/**'), self::SHOWN],
            Captures::class => [
                static fn(): object => Printing::present(new Glob('*/*')->captures('a/b')),
                self::SHOWN,
            ],
            Capture::class => [
                static fn(): object => Printing::present(Printing::present(new Glob('*')->captures('a'))->get(0)),
                self::SHOWN,
            ],
            Candidate::class => [static fn(): object => self::candidate(), self::SHOWN],
            GlobError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => new Glob(str_repeat(self::SECRET, 300))),
                self::SHOWN,
            ],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }

    /** The first candidate a glob's predicate is asked of. */
    private static function candidate(): object
    {
        $asked = null;
        $first = static function (Candidate $candidate) use (&$asked): bool {
            $asked ??= $candidate;

            return true;
        };
        new Glob('{a}', new GlobOptions()->slots(true))->captures('x', $first);

        return Printing::present($asked);
    }
}

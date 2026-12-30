<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Named\Budget;
use Lunarlight\Named\Nearest;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Named\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class NamedPrintsNothingTest extends TestCase
{
    /** What no printing may show of the made-up credential: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Named\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Budget::class => [static fn(): object => Budget::of(1, 3), self::SHOWN],
            Nearest::class => [null, self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string $held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, $held);
    }
}

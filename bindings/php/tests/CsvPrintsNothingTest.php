<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Csv;
use Lunarlight\Tests\Support\Printing;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Csv\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class CsvPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Csv\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{0: (Closure(): object)|null, 1?: string}>
     */
    public static function made(): array
    {
        return [
            // What a file holds is behind a method
            Csv\CsvError::class => [
                static fn(): object => Printing::thrown(
                    static fn(): mixed => new Csv\Reading()->text('"' . self::SECRET),
                ),
                self::SHOWN,
            ],
            Csv\Limits::class => [static fn(): object => new Csv\Limits()],
            Csv\Reading::class => [static fn(): object => new Csv\Reading(), self::SHOWN],
            Csv\Table::class => [static fn(): object => new Csv\Reading()->text(self::SECRET . "\n"), self::SHOWN],
            Csv\Row::class => [
                static fn(): object => new Csv\Reading()->text(self::SECRET . "\n")->rows()[0],
                self::SHOWN,
            ],
            Csv\Writer::class => [static fn(): object => new Csv\Writer(), self::SHOWN],
            Csv\Guard::class => [null, self::SHOWN],
        ];
    }

    /** @param (Closure(): object)|null $made */
    #[DataProvider('made')]
    public function testNoPrintingShowsWhatItHolds(?Closure $made, string ...$held): void
    {
        Printing::showsNothing((string) $this->dataName(), $made, ...$held);
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Lunarlight\Tests\Support\Printing;
use Lunarlight\Units\Duration;
use Lunarlight\Units\Places;
use Lunarlight\Units\Rate as TimeRate;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\TimeError;
use Lunarlight\Units\UnitsError;
use Lunarlight\Units\Written;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * Nothing a class of `Lunarlight\Units\` holds can be printed (AGENTS.md rule 3), as
 * {@see Printing::showsNothing()} prints it, and NothingPrintsTest holds every class the extension
 * registers to a test of its component. The credentials here are made up, and spelled in two halves
 * so that no scanner reads them as real ones.
 */
final class UnitsPrintsNothingTest extends TestCase
{
    private const string SECRET = 'whsec_' . 'n0t-a-real-one-4u';

    /** What no printing may show of {@see self::SECRET}: it, without the prefix every vendor shares. */
    private const string SHOWN = 'n0t-a-real-one-4u';

    /**
     * Every class of `Lunarlight\Units\` the extension registers objects of, each made holding a
     * credential wherever it can hold one, with the text it holds that nothing may show; or `null`
     * for a class that has static methods alone, of which no object is made.
     *
     * @return array<string, array{(Closure(): object)|null, string}>
     */
    public static function made(): array
    {
        return [
            Size::class => [null, self::SHOWN],
            Places::class => [static fn(): object => Places::one(), self::SHOWN],
            Written::class => [static fn(): object => Written::of(1_500_000_000, System::Decimal), self::SHOWN],
            UnitsError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Size::read(self::SECRET)),
                self::SHOWN,
            ],
            Duration::class => [null, self::SHOWN],
            TimeRate::class => [static fn(): object => TimeRate::read('120/m'), self::SHOWN],
            TimeError::class => [
                static fn(): object => Printing::thrown(static fn(): mixed => Duration::read(self::SECRET)),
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
}

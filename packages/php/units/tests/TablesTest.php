<?php

declare(strict_types=1);

namespace Lunarlight\Units\Tests;

use Lunarlight\Tools\Tables;
use Lunarlight\Units\Places;
use Lunarlight\Units\Reason;
use Lunarlight\Units\Size;
use Lunarlight\Units\Unit;
use Lunarlight\Units\UnitsError;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
    /** The tables of lengths of time and rates, which this package does not have, nor any PHP engine. */
    private const array PASSED_OVER = ['TIME' => true];

    public function testTheBoundsAreTheCrates(): void
    {
        self::assertSame(
            [
                'MOST_BYTES' => (string) Size::MOST_BYTES,
                'MOST_FRACTION_DIGITS' => Size::MOST_FRACTION_DIGITS,
                'MOST_PLACES' => Places::MOST,
                'MOST_TEXT_BYTES' => Size::MOST_TEXT_BYTES,
                'PLACES' => Places::one()->get(),
            ],
            array_diff_key(
                Tables::of('units'),
                ['KINDS' => true, 'MEANT' => true, 'UNITS' => true, ...self::PASSED_OVER],
            ),
        );
    }

    /** The lengths of time and rates, which this package passes over, are among the crate's tables. */
    public function testTheTablesPassedOverAreTheCrates(): void
    {
        self::assertSame(self::PASSED_OVER, array_intersect_key(self::PASSED_OVER, Tables::of('units')));
    }

    public function testEachUnitHasTheCratesSymbolAndSize(): void
    {
        self::assertSame(
            Tables::of('units')['UNITS'] ?? null,
            array_map(static fn(Unit $unit): array => [$unit->value, (string) $unit->bytes()], Unit::cases()),
        );
    }

    public function testAUnitsMeantSymbolIsSaidInTheCratesWords(): void
    {
        self::assertSame(Tables::of('units')['MEANT'] ?? null, UnitsError::meantSays('{meant}'));
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        self::assertSame(
            Tables::of('units')['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Csv\Tests;

use Lunarlight\Csv\Guard;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Reason;
use Lunarlight\Csv\Writer;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** What is written in two languages is the same in both: the Rust crate's tables say what it is. */
final class TablesTest extends TestCase
{
    public function testTheBoundsSignsAndDelimitersAreTheCrates(): void
    {
        self::assertSame(
            [
                'DELIMITERS' => Reading::DELIMITERS,
                'MARK' => Writer::MARK,
                'MOST_BYTES' => Limits::MOST_BYTES,
                'MOST_CELLS' => Limits::MOST_CELLS,
                'MOST_CELL_BYTES' => Limits::MOST_CELL_BYTES,
                'MOST_FILE_CELLS' => Limits::MOST_FILE_CELLS,
                'MOST_ROWS' => Limits::MOST_ROWS,
                'MOST_ROW_BYTES' => Limits::MOST_ROW_BYTES,
                'SIGNS' => Guard::SIGNS,
            ],
            array_diff_key(Tables::of('csv'), ['KINDS' => true]),
        );
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        self::assertSame(
            Tables::of('csv')['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
    }
}

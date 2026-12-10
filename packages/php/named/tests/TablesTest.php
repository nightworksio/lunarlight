<?php

declare(strict_types=1);

namespace Lunarlight\Named\Tests;

use Lunarlight\Named\Budget;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The standard budget is the Rust crate's, so that the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheStandardBudgetIsTheRustCrates(): void
    {
        $standard = Budget::standard();

        self::assertSame(
            Tables::of('named')['STANDARD_BUDGET'] ?? null,
            ['fewest' => $standard->fewest(), 'letters_per_edit' => $standard->lettersPerEdit()],
        );
    }
}

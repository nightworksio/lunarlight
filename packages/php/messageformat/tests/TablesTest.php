<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Lunarlight\MessageFormat\Internal\Mistake;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The kinds a function answers with are the Rust crate's table, so the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheKindsAFunctionAnswersWithAreTheRustCrates(): void
    {
        self::assertSame(Tables::of('messageformat')['FUNCTION_ERROR_KINDS'] ?? null, Mistake::KINDS);
    }
}

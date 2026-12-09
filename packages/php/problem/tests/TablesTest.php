<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Tests;

use Lunarlight\Problem\Index;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The version of the index is the Rust crate's table, so the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheVersionIsTheRustCrates(): void
    {
        self::assertSame(Tables::of('problem')['VERSION'] ?? null, Index::VERSION);
    }
}

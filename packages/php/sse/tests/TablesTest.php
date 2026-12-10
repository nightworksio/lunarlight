<?php

declare(strict_types=1);

namespace Lunarlight\Sse\Tests;

use Lunarlight\Sse\Limits;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The limits a caller is given where it sets none are the Rust crate's, so the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheDefaultLimitsAreTheRustCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('sse')['LIMITS'] ?? null,
            ['event' => $limits->mostEvent(), 'held' => $limits->mostHeld(), 'line' => $limits->mostLine()],
        );
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use Lunarlight\Json\Limits;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The limits a caller is given where it sets none are the Rust crate's, so the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheDefaultLimitsAreTheRustCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('json')['LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'depth' => $limits->mostDepth()],
        );
        self::assertSame(
            Tables::of('json')['LIMITS'] ?? null,
            ['bytes' => Limits::BYTES, 'depth' => Limits::DEPTH],
            'the default limits are named',
        );
    }
}

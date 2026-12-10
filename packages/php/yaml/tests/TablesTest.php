<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Tests;

use Lunarlight\Tools\Tables;
use Lunarlight\Yaml\Limits;
use Lunarlight\Yaml\Options;
use PHPUnit\Framework\TestCase;

/** The limits a caller is given where it sets none are the Rust crate's, so the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheDefaultLimitsAreTheRustCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('yaml')['LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'depth' => $limits->mostDepth()],
        );
        self::assertSame(
            Tables::of('yaml')['LIMITS'] ?? null,
            ['bytes' => Limits::BYTES, 'depth' => Limits::DEPTH],
            'the default limits are named',
        );
        self::assertSame(Tables::of('yaml')['VALUES'] ?? null, new Options()->values);
    }
}

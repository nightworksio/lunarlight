<?php

declare(strict_types=1);

namespace Lunarlight\Crypto\Tests;

use Lunarlight\Crypto\Limits;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;

/** The limits a caller is given where it sets none are the Rust crate's, so the two cannot drift. */
final class TablesTest extends TestCase
{
    public function testTheDefaultLimitsAreTheRustCrates(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('crypto')['JWK_LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'keys' => $limits->mostKeys()],
        );
    }
}

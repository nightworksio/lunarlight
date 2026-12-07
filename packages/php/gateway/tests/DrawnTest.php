<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Lunarlight\Gateway\Internal\Drawn;
use PHPUnit\Framework\TestCase;
use Random\Randomizer;

final class DrawnTest extends TestCase
{
    public function testADrawIsTwoBytesBigEndianOrNoneWhereTheHostHasNone(): void
    {
        $random = new Randomizer(new Script([0x12_34]));
        self::assertSame(0x12_34, Drawn::of($random));
        self::assertNull(Drawn::of($random));
        $drawn = Drawn::of(null);
        self::assertNotNull($drawn);
        self::assertGreaterThanOrEqual(0, $drawn);
        self::assertLessThanOrEqual(0xFFFF, $drawn);
    }
}

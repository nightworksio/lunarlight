<?php

declare(strict_types=1);

namespace KitFixture\Tests;

use KitFixture\Sum;
use PHPUnit\Framework\TestCase;

/** A test that passes, and that a mutant of `Sum::of` passes too: `$a - $b`
 * is 0 for 0 and 0 as well. */
final class SumTest extends TestCase
{
    public function testNothingAndNothingAreNothing(): void
    {
        self::assertSame(0, Sum::of(0, 0));
    }
}

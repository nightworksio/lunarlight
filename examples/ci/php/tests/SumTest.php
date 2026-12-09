<?php

declare(strict_types=1);

namespace KitFixture\Tests;

use KitFixture\Sum;
use PHPUnit\Framework\TestCase;

/** The test that kills every mutant of `Sum::of`. */
final class SumTest extends TestCase
{
    public function testTwoAndThreeAreFive(): void
    {
        self::assertSame(5, Sum::of(2, 3));
    }
}

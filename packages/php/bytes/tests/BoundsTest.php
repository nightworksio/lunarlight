<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;
use PHPUnit\Framework\TestCase;

final class BoundsTest extends TestCase
{
    public function testABoundIsACountAndNotNegative(): void
    {
        Bounds::counts();
        Bounds::counts(0, 1, PHP_INT_MAX);
        self::assertSame([0, PHP_INT_MAX], [Bounds::count(0), Bounds::count(PHP_INT_MAX)]);
        foreach ([-1, PHP_INT_MIN] as $bound) {
            try {
                Bounds::counts(1, $bound);
                self::fail("{$bound} is refused");
            } catch (InvalidArgumentException $error) {
                self::assertSame("a limit is a count, not {$bound}", $error->getMessage());
            }
            try {
                Bounds::count($bound);
                self::fail("{$bound} is refused alone");
            } catch (InvalidArgumentException $error) {
                self::assertSame("a limit is a count, not {$bound}", $error->getMessage());
            }
        }
    }
}

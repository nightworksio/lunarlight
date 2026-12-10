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
        foreach ([-1, PHP_INT_MIN] as $bound) {
            try {
                Bounds::counts(1, $bound);
                self::fail("{$bound} is refused");
            } catch (InvalidArgumentException $error) {
                self::assertSame("a limit is a count, not {$bound}", $error->getMessage());
            }
        }
    }
}

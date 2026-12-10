<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use InvalidArgumentException;
use Lunarlight\Bytes\Limits;
use PHPUnit\Framework\TestCase;

/** The limits every reader's `Limits` extends with its own defaults, as Rust's generic one. */
final class LimitsTest extends TestCase
{
    public function testLimitsDefaultToTheReadersOwn(): void
    {
        $limits = self::reader();
        self::assertSame([1024, 16], [$limits->mostBytes(), $limits->mostDepth()]);
        $set = $limits->bytes(3)->depth(4);
        self::assertSame([3, 4], [$set->mostBytes(), $set->mostDepth()]);
        self::assertSame([3, 5], [$set->depth(5)->mostBytes(), $set->depth(5)->mostDepth()]);
        self::assertSame([1024, 16], [$limits->mostBytes(), $limits->mostDepth()], 'a setter answers new limits');
        self::assertSame($limits::class, $set::class, 'of the reader’s own class');
    }

    public function testABoundIsACount(): void
    {
        $sets = [
            static fn(Limits $limits): Limits => $limits->bytes(-1),
            static fn(Limits $limits): Limits => $limits->depth(-1),
        ];
        foreach ($sets as $set) {
            try {
                $set(self::reader());
                self::fail('a negative bound is refused');
            } catch (InvalidArgumentException $error) {
                self::assertSame('a limit is a count, not -1', $error->getMessage());
            }
        }
    }

    /** A reader's limits: 1024 bytes and 16 deep by default. */
    private static function reader(): Limits
    {
        return new readonly class extends Limits {
            public function __construct(int $bytes = 1024, int $depth = 16)
            {
                parent::__construct($bytes, $depth);
            }
        };
    }
}

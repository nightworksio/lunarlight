<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Drawn;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class DrawnTest extends TestCase
{
    public function testTheBytesAreHandedOutInOrderAsManyAsAreAsked(): void
    {
        $draw = Drawn::of('abcdef');
        self::assertSame('ab', $draw(2));
        self::assertSame('cde', $draw(3));
        self::assertSame('f', $draw(1));
        self::assertSame('', $draw(0));
    }

    public function testFewerBytesThanAreAskedAreNone(): void
    {
        $draw = Drawn::of('abc');
        self::assertSame('a', $draw(1));
        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('no more bytes were drawn');
        $draw(3);
    }
}

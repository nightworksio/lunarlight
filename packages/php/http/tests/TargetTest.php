<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Target;
use Lunarlight\Http\TargetError;
use Lunarlight\Http\TargetKind;
use PHPUnit\Framework\TestCase;

final class TargetTest extends TestCase
{
    public function testATargetIsKeptAsItArrivedAndBoundAsTheCallerSays(): void
    {
        self::assertSame('/a?b=c', Target::read('/a?b=c')->asString());
        try {
            Target::read('/abc', 3);
            self::fail('the target was taken');
        } catch (TargetError $refused) {
            self::assertSame([TargetKind::TooLong, 3], [$refused->reason, $refused->at]);
            self::assertSame('the target is longer than is read, at byte 3', $refused->getMessage());
        }
        foreach (TargetKind::cases() as $kind) {
            self::assertNotSame('', $kind->says());
        }
    }
}

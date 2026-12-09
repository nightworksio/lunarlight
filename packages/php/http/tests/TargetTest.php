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
        self::assertSame(['Artists', 'AC/DC'], Target::read('/Artists/AC%2FDC')->segments());
        foreach (
            [
                ['/public%2F..%2Fadmin', TargetKind::Segment, 1],
                ['/a/b%2F', TargetKind::Segment, 3],
                ['/b/a.%2Fc', TargetKind::Trimmed, 3],
                ['/a%0D%0Ab', TargetKind::Control, 2],
                ['/a%7F', TargetKind::Control, 2],
            ] as [$raw, $kind, $at]
        ) {
            try {
                Target::read($raw);
                self::fail("{$raw} was taken");
            } catch (TargetError $refused) {
                self::assertSame([$kind, $at], [$refused->reason, $refused->at], $raw);
            }
        }
        foreach (TargetKind::cases() as $kind) {
            self::assertNotSame('', $kind->says());
        }
        self::assertSame(
            "a target's path holds no dot segment, empty segment, `;` or encoded backslash, encoded slashes included",
            TargetKind::Segment->says(),
        );
    }
}

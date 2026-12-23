<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use PHPUnit\Framework\TestCase;

/**
 * The enums whose cases are named as PHP's types or its words, as `Lunarlight\Cbor\Shape`'s
 * `Array`, are registered by their cases and their methods alone: a constructor, which PHP lets
 * no enum have, or a constant one declared would be passed over unseen. A build with debug
 * assertions, the one the suite loads, carries a function that tells what each declares besides
 * its cases.
 */
final class EnumerationTest extends TestCase
{
    public function testAnEnumNamedAsPhpsWordsDeclaresNothingButItsCases(): void
    {
        $declared = 'Lunarlight\Native\Tests\declaredBesideCases';
        self::assertIsCallable($declared);
        self::assertSame([
            'Lunarlight\Cbor\Reason: no constructor, 0 constants',
            'Lunarlight\Cbor\Shape: no constructor, 0 constants',
            'Lunarlight\Glob\Reason: no constructor, 0 constants',
            'Lunarlight\Ident\Reason: no constructor, 0 constants',
            'Lunarlight\Ip\Reason: no constructor, 0 constants',
            'Lunarlight\Json\RpcFlaw: no constructor, 0 constants',
            'Lunarlight\Secret\HostFault: no constructor, 0 constants',
            'Lunarlight\Units\Reason: no constructor, 0 constants',
            'Lunarlight\Units\TimeReason: no constructor, 0 constants',
        ], $declared());
    }
}

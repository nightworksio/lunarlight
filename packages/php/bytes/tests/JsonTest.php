<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Json;
use PHPUnit\Framework\TestCase;

final class JsonTest extends TestCase
{
    public function testAnObjectIsReadIntoItsMembersAndAnythingElseIsNone(): void
    {
        self::assertSame(
            ['a' => [1, ['b' => null]], 'c' => 'd'],
            Json::object(" \t\n\r{\"a\":[1,{\"b\":null}],\"c\":\"d\"}"),
        );
        self::assertSame([], Json::object('{}'));
        self::assertSame(["\0x" => 1], Json::object('{"\u0000x":1}'));
        foreach (['[1]', '[]', '"a"', '1', 'null', '', '{', '{"a":1}x', 'x{}'] as $other) {
            self::assertNull(Json::object($other), $other);
        }
    }

    public function testANumberPastTheLargestIsRefusedAtAnyDepth(): void
    {
        foreach (['{"a":1e999}', '{"a":-1e999}', '{"a":[1,[2,{"b":1e999}]]}'] as $endless) {
            self::assertNull(Json::object($endless), $endless);
        }
        self::assertSame(['a' => 1.0e308, 'b' => [-1.0e308]], Json::object('{"a":1e308,"b":[-1e308]}'));
    }

    public function testValuesAreWithin127ListsAndObjectsAndNoDeeper(): void
    {
        $within = static fn(int $depth): string => '{"a":' . str_repeat('[', $depth - 1)
            . str_repeat(']', $depth - 1) . '}';
        self::assertNotNull(Json::object($within(127)));
        self::assertNull(Json::object($within(128)));
    }

    public function testAnyValueIsJsonAsTheCrateReadsIt(): void
    {
        $deepest = str_repeat('[', 127) . str_repeat(']', 127);
        foreach (['null', ' 1 ', '"\u0000"', '[1]', '{"a":{}}', $deepest] as $json) {
            self::assertTrue(Json::valid($json), $json);
        }
        foreach (['', 'nul', '[1e999]', '-1e999', '{"a":1', str_repeat('[', 128) . str_repeat(']', 128)] as $not) {
            self::assertFalse(Json::valid($not), $not);
        }
    }

    public function testAMemberIsAListOnlyWhereItWasWrittenAsOne(): void
    {
        self::assertTrue(Json::listed('{"keys":[]}', 'keys'));
        self::assertTrue(Json::listed('{"\u0000":1,"keys":[{"\u0000":2}]}', 'keys'));
        foreach (['{"keys":{}}', '{"keys":{"0":1}}', '{"keys":1}', '{}', '[[]]', '{"other":[]}'] as $not) {
            self::assertFalse(Json::listed($not, 'keys'), $not);
        }
    }
}

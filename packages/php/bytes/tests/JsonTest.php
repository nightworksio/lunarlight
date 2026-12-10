<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Lunarlight\Bytes\Json;
use Lunarlight\Bytes\Utf8;
use PHPUnit\Framework\TestCase;
use stdClass;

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
        // A backslash written twice before `u0000` is a backslash, and no U+0000.
        self::assertTrue(Json::listed('{"\\\\u0000":1,"\u0000":2,"keys":[]}', 'keys'));
        foreach (['{"keys":{}}', '{"keys":{"0":1}}', '{"keys":1}', '{}', '[[]]', '{"other":[]}'] as $not) {
            self::assertFalse(Json::listed($not, 'keys'), $not);
        }
    }

    public function testATreeKeepsObjectsAndListsApartAndEveryNulWhereItWasWritten(): void
    {
        self::assertEquals([(object) ['a' => [1, (object) []], 'b' => []]], Json::tree('{"a":[1,{}],"b":[]}'));
        $read = Json::tree('{"\u0000": "x\u0000", "\\\\u0000": [{"\u0000y": "\\\\u0000"}]}');
        self::assertNotNull($read);
        self::assertSame(
            ["\0" => "x\0", '\\u0000' => [["\0y" => '\\u0000']]],
            json_decode((string) json_encode(self::plain($read[0])), true),
        );
        $deep = str_repeat('[', 128) . str_repeat(']', 128);
        foreach (['{"\u0000":1e400}', '[1e400]', '{"\u0000":', '{"\u0000":1,"\ufdd0":2}x', $deep] as $not) {
            self::assertNull(Json::tree($not), $not);
        }
        // Where the text holds the first noncharacter, another stands for U+0000.
        self::assertEquals(
            [(object) ["\0" => "\u{FDD0}", "\0\u{FDD1}" => 1]],
            Json::tree('{"\u0000":"\ufdd0","\u0000\ufdd1":1}'),
        );
    }

    /**
     * U+FDD0 and a character that follows it nowhere in the text stand for U+0000 while it is read,
     * so a text that holds every noncharacter, or U+FDD0 followed by many characters, is read.
     */
    public function testAPairTheTextHoldsNowhereStandsForNul(): void
    {
        $every = '';
        for ($code = 0xFDD0; $code <= 0xFDEF; ++$code) {
            $every .= Utf8::chr($code) . Utf8::chr(0xFDD0);
        }
        self::assertEquals([(object) ["\0" => $every]], Json::tree("{\"\\u0000\":\"{$every}\"}"));
        self::assertEquals(
            [(object) ["\0" => "\u{FDD0}\0", "\0\u{FDD1}" => "\u{FDD0}\u{FDD1}"]],
            Json::tree('{"\u0000":"\ufdd0\u0000","\u0000\ufdd1":"\ufdd0\ufdd1"}'),
        );
        // U+FDD0 followed by every character to U+FFFF and some past it, so the pair is of one
        // written as two surrogates whose halves both have bits set.
        $followed = '';
        foreach ([[0xFDD1, 0xFFFF], [0x10000, 0x10400]] as [$from, $to]) {
            for ($code = $from; $code <= $to; ++$code) {
                $followed .= Utf8::chr(0xFDD0) . Utf8::chr($code);
            }
        }
        self::assertEquals(
            [(object) ["\0" => 1, 'a' => $followed, "\0\0" => ["\0"]]],
            Json::tree("{\"\\u0000\":1,\"a\":\"{$followed}\",\"\\u0000\\u0000\":[\"\\u0000\"]}"),
        );
        self::assertEquals([(object) ["\0" => 1, "\u{FDEF}" => 2]], Json::tree("{\"\\u0000\":1,\"\\uFDEF\":2}"));
        // A U+FDD0 after another is looked at too, and the names of an object each, not its last.
        self::assertEquals(
            [(object) ["\0" => 1, "\u{FDD0}\u{FDD0}\u{FDD1}" => 2]],
            Json::tree('{"\u0000":1,"\ufdd0\ufdd0\ufdd1":2}'),
        );
        self::assertEquals(
            [(object) ["\0" => 1, "\u{FDD0}\u{FDD1}x" => 2, 'z' => 3]],
            Json::tree('{"\u0000":1,"\ufdd0\ufdd1x":2,"z":3}'),
        );
        // A text that is no JSON is not read, as one without U+0000 is not.
        self::assertNull(Json::tree('{"\u0000":1,"a":"\ud800x"'));
    }

    /** A text whose U+FDD0 is followed by every character there is has no pair to stand for U+0000. */
    public function testATextThatLeavesNoPairIsNotRead(): void
    {
        $every = '';
        foreach ([[0x1, 0xD7FF], [0xE000, 0xFDCF], [0xFDD1, 0x10FFFF]] as [$from, $to]) {
            for ($code = $from; $code <= $to; ++$code) {
                $every .= "\u{FDD0}" . Utf8::chr($code);
            }
        }
        $json = '{"\u0000":1,"a":' . json_encode($every, JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR) . '}';
        unset($every);
        self::assertNull(Json::tree($json));
    }

    /**
     * A run of backslashes before `u0000` escapes U+0000 where it is odd, its pairs each an escaped
     * backslash, and escapes none where it is even.
     */
    public function testARunOfBackslashesEscapesNulWhereItIsOdd(): void
    {
        $read = Json::tree(<<<'JSON'
            {"\u0000":1,"\\\u0000":3,"\\\\u0000":4,"\\\\\u0000":5}
            JSON);
        self::assertNotNull($read);
        self::assertSame(
            ["\0" => 1, "\\\0" => 3, '\\\\u0000' => 4, "\\\\\0" => 5],
            self::plain($read[0]),
        );
    }

    /** `value` with each object an array, which `json_encode` writes with every name. */
    private static function plain(mixed $value): mixed
    {
        if ($value instanceof stdClass) {
            $value = get_object_vars($value);
        }

        return \is_array($value) ? array_map(self::plain(...), $value) : $value;
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use InvalidArgumentException;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\JsonObject;
use Lunarlight\Json\Limits;
use Lunarlight\Json\NewValue;
use Lunarlight\Json\Pointer;
use Lunarlight\Json\Reason;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class JsonTest extends TestCase
{
    private static function error(string $text, Limits $limits = new Limits()): JsonError
    {
        try {
            Json::read($text, $limits);
        } catch (JsonError $error) {
            return $error;
        }
        self::fail("{$text} was read");
    }

    public function testATextIsReadAsTheValueItSays(): void
    {
        $value = Json::read(
            "\u{feff} {\"a\": [true, false, null, \"x\\u00e9\\ud83d\\ude00\\n\", -1.5e+3], \"1\": {}, \"b\": null}",
        );
        self::assertInstanceOf(JsonObject::class, $value);
        self::assertEquals([true, false, null, "x\u{e9}\u{1f600}\n", new JsonNumber('-1.5e+3')], $value->member('a'));
        self::assertEquals(new JsonObject([]), $value->member('1'));
        self::assertNull($value->member('b'));
        self::assertTrue($value->has('b'));
        self::assertFalse($value->has('c'));
        self::assertSame(['a', '1', 'b'], array_column($value->members(), 0));
        self::assertSame([], Json::read('[]'));
        self::assertSame('', Json::read('""'));
        self::assertSame("\0", Json::read('"\u0000"'));
        self::assertSame("\u{e9}a\u{e9}", Json::read('"\u00e9a\u00E9"'));
    }

    public function testAMarkAtTheStartIsPassedOverAndNothingElse(): void
    {
        self::assertSame([3, 5], Json::parse("\u{feff}[]")->root()->span);
        self::assertEquals(new JsonNumber('7'), Json::read("\u{feff}7"));
    }

    public function testEachValueStandsAtItsBytesInTheOrderItStarts(): void
    {
        $document = Json::parse('[{"a": 1}, "b"]');
        self::assertSame(
            [[0, 15], [1, 9], [7, 8], [11, 14]],
            array_map(static fn($node): array => $node->span, $document->values()),
        );
    }

    public function testAnExponentIsReadWithOrWithoutItsSign(): void
    {
        self::assertEquals([new JsonNumber('1e5'), new JsonNumber('2E-7')], Json::read('[1e5, 2E-7]'));
    }

    public function testASurrogateIsReadOnlyInItsPair(): void
    {
        self::assertSame("\u{10000}\u{10ffff}", Json::read('"\ud800\udc00\udbff\udfff"'));
        self::assertSame("\u{d7ff}\u{e000}", Json::read('"\ud7ff\ue000"'));
        foreach (['"\udc00\udc00"', '"\ud800\ue000"', '"\ud800\udbff"', '"\udfff"'] as $text) {
            self::assertSame(['surrogate', 1], [self::error($text)->kind, self::error($text)->at]);
        }
    }

    public function testAnObjectOpensOneLevelAsAnArrayDoes(): void
    {
        self::assertEquals(
            new JsonObject(['a' => new JsonObject([])]),
            Json::read('{"a": {}}', new Limits()->depth(2)),
        );
        self::assertSame('too_deep', self::error('{"a": {"b": {}}}', new Limits()->depth(2))->kind);
    }

    public function testTheKeysWrittenTwiceAreListedInTheOrderOfTheLaterKey(): void
    {
        $document = Json::parse('{"a": 1, "a": {"b": 1, "b": {"c": 1, "c": 2}}}');
        self::assertSame([[[1, 4], [9, 12]], [[15, 18], [23, 26]], [[29, 32], [37, 40]]], $document->duplicates);
        // Each is found once its later value is read, the outer last, and the earlier value of
        // one stands before the later value of the one listed before it.
        $document = Json::parse('{"b":{"b":1,"b":{"b":1,"b":1}},"b":1}');
        self::assertSame([[[6, 9], [12, 15]], [[17, 20], [23, 26]], [[1, 4], [31, 34]]], $document->duplicates);
    }

    public function testALineIsCountedFromTheFirstByteToTheByteRefused(): void
    {
        self::assertSame(2, self::error("\n")->textLine);
        self::assertSame(2, self::error("[\r\n")->textLine);
        self::assertSame(3, self::error("[\r\n\n")->textLine);
        // A `\r` whose `\n` is the byte refused ends no line of its own, as in Rust.
        $error = self::error("1\r\n", new Limits()->bytes(2));
        self::assertSame(['too_large', 2, 1], [$error->kind, $error->at, $error->textLine]);
        self::assertSame(2, self::error("1\r\n]", new Limits()->bytes(3))->textLine);
    }

    public function testAKeyWrittenTwiceIsNoticedAndItsValueIsNotGiven(): void
    {
        $document = Json::parse('{"a": {"b": 1, "b": 2, "b": 3}, "a": 4}');
        self::assertSame([[[7, 10], [15, 18]], [[15, 18], [23, 26]], [[1, 4], [32, 35]]], $document->duplicates);
        self::assertSame(
            [false, true, true, true, false, false],
            array_map(static fn($node): bool => $node->shadowed, $document->values()),
        );
        $inner = $document->values()[1]->value();
        self::assertInstanceOf(JsonObject::class, $inner);
        self::assertEquals(new JsonNumber('3'), $inner->member('b'));
        $error = self::error('{"a": 1, "a": 2}');
        self::assertSame(
            ['repeated', Reason::Repeated, 9, 1],
            [$error->kind, $error->reason, $error->at, $error->textLine],
        );
        self::assertSame('line 1: an object has a key more than once', $error->getMessage());
    }

    public function testARefusalSaysWhereAndNeverWhatTheTextSays(): void
    {
        $error = self::error("{\n\"secret-value\": tru\r\n}");
        self::assertSame(['unexpected', 18, 2], [$error->kind, $error->at, $error->textLine]);
        self::assertStringNotContainsString('secret', $error->getMessage());
        self::assertSame(3, self::error("[\r\r1,]")->textLine);
        self::assertSame(1, self::error('')->textLine);
        self::assertSame('line 1: the text ends before the value does', self::error('')->getMessage());
    }

    /** @return iterable<string, array{string, string, int}> */
    public static function refusals(): iterable
    {
        yield 'a byte no character has' => ["[\"a\xffb\"]", 'unexpected', 3];
        yield 'half a character at the end' => ["\"\xc3", 'unexpected', 1];
        yield 'an escape cut short' => ['"\u12', 'end', 5];
        yield 'an escape cut short by a digit' => ['"\u123', 'end', 6];
        yield 'an escape with three digits' => ['"\u123x"', 'escape', 1];
        yield 'a backslash at the end' => ['"\\', 'end', 2];
        yield 'a high half then no escape' => ['"\ud800x"', 'surrogate', 1];
        yield 'a high half then a cut escape' => ['"\ud800\u00', 'end', 11];
        yield 'a high half then a wrong escape' => ['"\ud800\u00g0"', 'escape', 7];
        yield 'a word cut short' => ['nul', 'unexpected', 0];
        yield 'a number with a leading zero' => ['-01', 'number', 0];
        yield 'a sign before no digit' => ['-a', 'number', 0];
        yield 'an exponent before no digit' => ['1e+', 'number', 0];
        yield 'a key with no colon' => ['{"a" 1}', 'unexpected', 5];
        yield 'a key that ends the text' => ['{"a"', 'end', 4];
        yield 'an object that ends after a comma' => ['{"a":1,', 'end', 7];
        yield 'an array without a comma' => ['[1 2]', 'unexpected', 3];
        yield 'a second value' => ['1 2', 'trailing', 2];
    }

    #[DataProvider('refusals')]
    public function testWhatIsNotJsonIsRefusedByItsReason(string $text, string $kind, int $at): void
    {
        $error = self::error($text);
        self::assertSame([$kind, $at], [$error->kind, $error->at]);
    }

    public function testTheLimitsBoundTheBytesAndTheDepth(): void
    {
        self::assertSame([1024 * 1024, 128], [new Limits()->mostBytes(), new Limits()->mostDepth()]);
        $error = self::error('[1, 2]', new Limits()->bytes(5)->depth(4));
        self::assertSame(
            ['too_large', 5, 'line 1: the text is longer than 5 bytes'],
            [$error->kind, $error->at, $error->getMessage()],
        );
        $error = self::error('[[[]]]', new Limits()->depth(2));
        self::assertSame(
            ['too_deep', 2, 'line 1: the text nests deeper than 2'],
            [$error->kind, $error->at, $error->getMessage()],
        );
        self::assertSame([[[]]], Json::read('[[[]]]', new Limits()->bytes(6)->depth(3)));
        self::assertSame(1, (int) Json::parse('1', new Limits()->bytes(1)->depth(0))->root()->said());
    }

    public function testALimitIsNotNegative(): void
    {
        $this->expectExceptionObject(new InvalidArgumentException('a limit is a count, not -1'));
        new Limits()->depth(-1);
    }

    public function testALimitOfNothingIsALimit(): void
    {
        $none = new Limits()->bytes(0)->depth(0);
        self::assertSame([0, 0], [$none->mostBytes(), $none->mostDepth()]);
        self::assertSame('too_large', self::error('1', $none)->kind);
    }

    public function testABytesLimitIsNotNegative(): void
    {
        $this->expectExceptionObject(new InvalidArgumentException('a limit is a count, not -2'));
        new Limits()->bytes(-2);
    }

    public function testEachLimitIsSetAloneOnNewLimits(): void
    {
        $limits = new Limits()->bytes(5);
        self::assertSame([5, Limits::DEPTH], [$limits->mostBytes(), $limits->mostDepth()]);
        $limits = $limits->depth(4);
        self::assertSame([5, 4], [$limits->mostBytes(), $limits->mostDepth()]);
        $limits = new Limits()->depth(4);
        self::assertSame([Limits::BYTES, 4], [$limits->mostBytes(), $limits->mostDepth()]);
    }

    public function testEveryReasonSaysWhatItMeans(): void
    {
        foreach (Reason::cases() as $reason) {
            self::assertNotSame('', $reason->says(0));
        }
    }

    public function testAStringIsQuotedAsJsonStringifyWritesIt(): void
    {
        self::assertSame(
            '"\b\f\n\r\t\u0001\u001f ' . "\x7f\u{2028}/\u{e9}" . '\"\\\\' . "\u{fffd}" . '"',
            Json::quoted("\x08\x0c\n\r\t\x01\x1f \x7f\u{2028}/\u{e9}\"\\\xff"),
        );
        self::assertSame('""', Json::quoted(''));
    }

    public function testNothingADocumentHoldsIsDumped(): void
    {
        $document = Json::parse('{"access_token": "hunter2", "hunter3": [4545, {"pin": true}], "refresh": null}');
        $root = $document->root();
        [$token, $keyed] = $root->children();
        $value = $document->value();
        self::assertInstanceOf(JsonObject::class, $value);
        $items = $value->member('hunter3');
        self::assertIsArray($items);
        $number = $items[0];
        self::assertInstanceOf(JsonNumber::class, $number);
        $pointer = Pointer::parse('/hunter3/1/pin');
        $written = NewValue::array([NewValue::string('hunter2'), NewValue::object([['pin', NewValue::null()]])]);
        $key = $keyed->key;
        self::assertNotNull($key);
        $shown = [$document, $root, $token, $key, $value, $number, $pointer, $written];
        foreach ($shown as $one) {
            ob_start();
            var_dump($one);
            $dumped = (string) ob_get_clean();
            foreach ([$dumped, print_r($one, true), Dumps::of($one)] as $dump) {
                self::assertDoesNotMatchRegularExpression('/hunter|4545|pin|true|access|refresh/', $dump);
            }
        }
        self::assertSame(['bytes' => 78, 'values' => 7], $document->__debugInfo());
        self::assertSame(['kind' => 'object', 'span' => [0, 78]], $root->__debugInfo());
        self::assertSame(['kind' => 'string', 'span' => [17, 26]], $token->__debugInfo());
        self::assertSame(['span' => [28, 37]], $keyed->key?->__debugInfo());
        self::assertSame(['members' => 3], $value->__debugInfo());
        self::assertSame([], $number->__debugInfo());
        self::assertSame(
            [['hunter3'], 'hunter2', 'access_token', '', '4545', ['hunter3', '1', 'pin'], '["hunter2",{"pin":null}]'],
            [
                $keyed->path(),
                $token->said(),
                $token->name(),
                $root->name(),
                $number->written(),
                $pointer->tokens(),
                $written->compact(),
            ],
        );
    }
}

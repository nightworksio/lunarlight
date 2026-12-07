<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use InvalidArgumentException;
use Lunarlight\Json\Json;
use Lunarlight\Json\JsonError;
use Lunarlight\Json\JsonNumber;
use Lunarlight\Json\JsonObject;
use Lunarlight\Json\Limits;
use Lunarlight\Json\Reason;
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
        $value = Json::read("\u{feff} {\"a\": [true, false, null, \"x\\u00e9\\ud83d\\ude00\\n\", -1.5e+3], \"1\": {}, \"b\": null}");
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
    }

    public function testAKeyWrittenTwiceIsNoticedAndItsValueIsNotGiven(): void
    {
        $document = Json::parse('{"a": {"b": 1, "b": 2, "b": 3}, "a": 4}');
        self::assertSame([[[7, 10], [15, 18]], [[15, 18], [23, 26]], [[1, 4], [32, 35]]], $document->duplicates);
        self::assertSame(
            [false, true, true, true, false, false],
            array_map(static fn($node): bool => $node->shadowed, $document->values),
        );
        $inner = $document->values[1]->value();
        self::assertInstanceOf(JsonObject::class, $inner);
        self::assertEquals(new JsonNumber('3'), $inner->member('b'));
        $error = self::error('{"a": 1, "a": 2}');
        self::assertSame(['repeated', Reason::Repeated, 9, 1], [$error->kind, $error->reason, $error->at, $error->textLine]);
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
        self::assertSame([1024 * 1024, 128], [new Limits()->bytes, new Limits()->depth]);
        $error = self::error('[1, 2]', new Limits(5, 4));
        self::assertSame(['too_large', 5, 'line 1: the text is longer than 5 bytes'], [$error->kind, $error->at, $error->getMessage()]);
        $error = self::error('[[[]]]', new Limits(64, 2));
        self::assertSame(['too_deep', 2, 'line 1: the text nests deeper than 2'], [$error->kind, $error->at, $error->getMessage()]);
        self::assertSame([[[]]], Json::read('[[[]]]', new Limits(6, 3)));
        self::assertSame(1, (int) Json::parse('1', new Limits(1, 0))->root()->said);
    }

    public function testALimitIsNotNegative(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Limits(0, -1);
    }

    public function testABytesLimitIsNotNegative(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Limits(-1);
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
}

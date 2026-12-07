<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Closure;
use Lunarlight\Gateway\GatewayError;
use Lunarlight\Gateway\Internal\Frame;
use Lunarlight\Gateway\Kind;
use Lunarlight\Gateway\Limits;
use Lunarlight\Json\Node;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use RuntimeException;
use ValueError;

final class FrameTest extends TestCase
{
    /**
     * The kind and the offset `call` throws.
     *
     * @return array{string, ?int}
     */
    public static function refused(Closure $call): array
    {
        try {
            $call();
        } catch (GatewayError $error) {
            return [$error->kind(), $error->offset];
        }
        throw new RuntimeException('it was not refused');
    }

    private static function read(string $text, ?Limits $limits = null): Node
    {
        return Frame::read($text, $limits ?? new Limits());
    }

    public function testAFrameIsOneObjectWithinItsLimitsEachMemberOnce(): void
    {
        self::assertSame('object', self::read('{"op": 1}')->kind);
        self::assertSame(4, self::read("\u{feff} {\"op\": 1} ")->span[0]);
        self::assertSame(['unreadable', 1], self::refused(static fn() => self::read('{')));
        self::assertSame(['unreadable', 6], self::refused(static fn() => self::read("{\"a\":\"\xff\"}")));
        self::assertSame(['malformed', 0], self::refused(static fn() => self::read('[]')));
        self::assertSame(['repeated', 10], self::refused(static fn() => self::read('{"op": 1, "op": 2}')));
        self::assertSame(['repeated', 15], self::refused(static fn() => self::read('{"d": {"a": 1, "a": 1}, "d": 2}')));
        self::assertSame(['repeated', 10], self::refused(static fn() => self::read('{"é": 1, "é": 2}')));
        self::assertSame(['too_large', 8], self::refused(static fn() => self::read('{"op": 10}', new Limits(8, 1))));
        self::assertSame(['too_deep', 5], self::refused(static fn() => self::read('{"d":{}}', new Limits(8, 1))));
        self::assertSame(['too_deep', 0], self::refused(static fn() => self::read('{}', new Limits(8, 0))));
        self::assertSame([4 * 1024 * 1024, 128], [new Limits()->bytes, new Limits()->depth]);
        self::assertSame([0, 9], self::read('{"op": 1}', new Limits(9, 1))->span);
        $this->expectExceptionObject(new ValueError('a limit is a count, not -1 or 128'));
        new Limits(-1);
    }

    public function testALimitOfDepthIsACount(): void
    {
        $this->expectExceptionObject(new ValueError('a limit is a count, not 1 or -1'));
        new Limits(1, -1);
    }

    /** @return iterable<string, array{string, int}> */
    public static function unreadable(): iterable
    {
        yield 'a sign alone' => ['-', 0];
        yield 'a word cut short' => ['nul', 0];
        yield 'nothing' => ['', 0];
        yield 'a comma before the end' => ['[1,]', 3];
        yield 'a key that is no string' => ['{1: 2}', 1];
        yield 'an escape that is none' => ['"\x"', 1];
        yield 'a low surrogate alone' => ['"\ude00"', 1];
        yield 'two values' => ['1 2', 2];
    }

    #[DataProvider('unreadable')]
    public function testWhatIsNotJsonIsUnreadableWhereItIsWrong(string $text, int $at): void
    {
        self::assertSame(['unreadable', $at], self::refused(static fn() => Frame::parse($text, 1000, 10)));
    }

    public function testItsMembersAreReadWhereTheyAreOfTheirTypeAndNoneWhereMissingOrNull(): void
    {
        $text = '{"s": 7, "t": null, "n": -1, "f": 1.5, "x": "a\"b", "big": 9223372036854775808, "most": 9223372036854775807, "far": 99999999999999999999, "zero": 0, "yes": true, "list": [1]}';
        $root = self::read($text);
        self::assertSame(7, Frame::optional($root, 's', Frame::count(...)));
        self::assertNull(Frame::optional($root, 't', Frame::count(...)));
        self::assertNull(Frame::optional($root, 'missing', Frame::count(...)));
        self::assertSame('a"b', Frame::optional($root, 'x', Frame::text(...)));
        self::assertSame(PHP_INT_MAX, Frame::optional($root, 'most', Frame::count(...)));
        self::assertSame(0, Frame::optional($root, 'zero', Frame::count(...)));
        self::assertTrue(Frame::optional($root, 'yes', Frame::bool(...)));
        foreach (['n', 'f', 'big', 'far', 'x', 'yes'] as $key) {
            self::assertSame(
                ['malformed', self::after($text, "\"{$key}\": ")],
                self::refused(static fn() => Frame::optional($root, $key, Frame::count(...))),
            );
        }
        self::assertSame(['malformed', 6], self::refused(static fn() => Frame::optional($root, 's', Frame::text(...))));
        self::assertNull(Frame::bool(Frame::member($root, 'x')));
        self::assertNull(Frame::count(null));
        self::assertNull(Frame::text(null));
        self::assertNull(Frame::member(Frame::member($root, 's'), 'anything'));
        self::assertNull(Frame::member(Frame::member($root, 'list'), '0'));
        self::assertNull(Frame::member(null, 'anything'));
        self::assertSame('"a\"b"', Frame::raw($text, Frame::member($root, 'x')));
        self::assertSame('null', Frame::raw($text, null));
    }

    public function testTheLastMemberOfANameIsReadWhereTheTextHasTwo(): void
    {
        $root = Frame::parse('{"a": 1, "a": 2}', 100, 10)->root();
        self::assertSame(2, Frame::count(Frame::member($root, 'a')));
    }

    /** The byte of `text` just after `written`. */
    private static function after(string $text, string $written): int
    {
        $at = strpos($text, $written);

        return $at === false ? throw new RuntimeException("no {$written}") : $at + \strlen($written);
    }

    public function testAStringIsWrittenAsJsonWritesIt(): void
    {
        self::assertSame('"plain"', Frame::quoted('plain'));
        self::assertSame(
            "\"a\\\"b\\\\c\\nd\\re\\tf\\u0001g\\u001fh\u{7f}é\"",
            Frame::quoted("a\"b\\c\nd\re\tf\u{1}g\u{1f}h\u{7f}é"),
        );
        self::assertSame("\"\u{fffd}\"", Frame::quoted("\xff"));
        self::assertSame('{}', Frame::trimmed(" \t\n\r{}\r\n\t "));
    }

    public function testAnErrorHasASentenceOfItsOwnForEachKind(): void
    {
        $sentences = array_map(static fn(Kind $kind): string => new GatewayError($kind)->getMessage(), Kind::cases());
        self::assertCount(16, array_unique($sentences));
        $error = new GatewayError(Kind::Refused, 7, 4004, 200, 'invalid_auth', 1500);
        self::assertSame(
            'the platform refused the token or the request for a connection, at byte 7, with close code 4004, with status 200, saying invalid_auth, for 1500 ms more',
            $error->getMessage(),
        );
        self::assertSame(
            ['refused', Kind::Refused, 7, 4004, 200, 'invalid_auth', 1500],
            [$error->kind(), $error->kind, $error->offset, $error->closeCode, $error->status, $error->said, $error->wait],
        );
        self::assertSame('there is no connection ready to send on', new GatewayError(Kind::NotReady)->getMessage());
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Bare;
use Lunarlight\Http\Headers;
use Lunarlight\Http\HttpDate;
use Lunarlight\Http\InnerList;
use Lunarlight\Http\Item;
use Lunarlight\Http\Response;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\RunInSeparateProcess;
use PHPUnit\Framework\TestCase;

final class HttpTest extends TestCase
{
    public function testAHeaderIsNamedInAnyCaseAndTheFirstIsRead(): void
    {
        $headers = [['Retry-After', '1'], ['retry-after', '2']];
        self::assertSame('1', Headers::first($headers, 'RETRY-after'));
        self::assertNull(Headers::first($headers, 'date'));
    }

    public function testAResponseAnswersFromItsHeadersAndIsDumpedWithoutWhatItCarries(): void
    {
        $response = new Response(429, [['Retry-After', '7'], ['Set-Cookie', 'hunter2']], 'token=hunter2');
        self::assertSame(
            ['7', 7.0, false],
            [$response->header('retry-after'), $response->retryAfter(), $response->succeeded()],
        );
        self::assertSame(['status' => 429, 'headers' => 2, 'body' => '13 bytes'], $response->__debugInfo());
        self::assertStringNotContainsString('hunter2', print_r($response, true));
        self::assertStringNotContainsString('hunter2', Dumps::of($response));
        self::assertSame(
            [[['Retry-After', '7'], ['Set-Cookie', 'hunter2']], 'token=hunter2'],
            [$response->headers(), $response->body()],
        );
        self::assertSame('longer than was read', new Response(200, [], null)->__debugInfo()['body']);
        self::assertSame(
            [true, true, false],
            [
                new Response(200, [], '')->succeeded(),
                new Response(299, [], '')->succeeded(),
                new Response(300, [], '')->succeeded(),
            ],
        );
        self::assertFalse(new Response(199, [], '')->succeeded());
    }

    public function testAWaitIsTheSecondsARetryAfterNamesUpToTheMostRustHolds(): void
    {
        self::assertSame(1.5, Headers::retryAfter([['Retry-After', '1.5']]));
        self::assertSame(18_446_744_073_709_550_000.0, Headers::retryAfter([['Retry-After', '18446744073709550000']]));
        self::assertNull(Headers::retryAfter([['Retry-After', '18446744073709551616']]));
        self::assertNull(Headers::retryAfter([['Retry-After', "\xff"]]));
        $longest = str_repeat('0', 63) . '1';
        self::assertSame(1.0, Headers::retryAfter([['Retry-After', "\n{$longest}\n"]]));
        self::assertNull(Headers::retryAfter([['Retry-After', "0{$longest}"]]));
        foreach (['in 5', '5 s', '-5', '5e3'] as $unread) {
            self::assertNull(Headers::retryAfter([['Retry-After', $unread]]), $unread);
        }
    }

    /**
     * A long run of white space inside the field is read once, also by PCRE without its JIT, which
     * would read it again from each of its characters were its end tried at every one.
     * A pattern compiled before keeps its JIT, so this has a process of its own.
     */
    #[RunInSeparateProcess]
    public function testALongRunOfWhiteSpaceInARetryAfterIsReadOnce(): void
    {
        $run = str_repeat(" \u{3000}", 100_000);
        $jit = ini_set('pcre.jit', '0');
        try {
            self::assertSame(5.0, Headers::retryAfter([['Retry-After', "{$run}5{$run}"]]));
            self::assertNull(Headers::retryAfter([['Retry-After', "5{$run}5{$run}"]]));
        } finally {
            ini_set('pcre.jit', (string) $jit);
        }
    }

    public function testAWaitIsMeasuredFromTheResponseDateToTheOneItNames(): void
    {
        $headers = [['Date', 'Sun, 06 Nov 1994 08:49:37 GMT'], ['Retry-After', 'Sun, 06 Nov 1994 08:51:37 GMT']];
        self::assertSame(120.0, Headers::retryAfter($headers));
        self::assertSame(784_111_777, HttpDate::seconds('Sun, 06 Nov 1994 08:49:37 GMT'));
    }

    public function testADictionaryHoldsEachMemberByItsKeyAKeyWrittenAgainInItsFirstPlace(): void
    {
        $members = Structured::dictionary('b=1, a=(x "y");p=?0, b=:aGk=:;q=@5, c=%"%c3%a9", d=-0.5, e');
        self::assertSame(['b', 'a', 'c', 'd', 'e'], array_keys($members));
        self::assertSame(
            self::said(new Item(new Bare('bytes', 'hi'), ['q' => new Bare('date', 5)])),
            self::said($members['b']),
        );
        self::assertSame(
            self::said(new InnerList(
                [new Item(new Bare('token', 'x')), new Item(new Bare('string', 'y'))],
                ['p' => new Bare('boolean', false)],
            )),
            self::said($members['a']),
        );
        self::assertSame(self::said(new Item(new Bare('display', "\u{e9}"))), self::said($members['c']));
        self::assertSame(self::said(new Item(new Bare('decimal', -500))), self::said($members['d']));
        self::assertSame(self::said(new Item(new Bare('boolean', true))), self::said($members['e']));
    }

    /**
     * What a member or an item says, each value read through its method: no comparison of two
     * objects reads a value, which no dump reaches.
     *
     * @return array<mixed>
     */
    private static function said(Item|InnerList|Bare $value): array
    {
        return match (true) {
            $value instanceof Bare => [$value->kind, $value->value()],
            $value instanceof Item => [self::said($value->bare), array_map(self::said(...), $value->parameters)],
            default => [array_map(self::said(...), $value->items), array_map(self::said(...), $value->parameters)],
        };
    }

    public function testABareItemIsDumpedByItsKindAlone(): void
    {
        $bare = new Bare('token', 'hunter2');
        self::assertSame(['kind' => 'token'], $bare->__debugInfo());
        self::assertStringNotContainsString('hunter2', print_r($bare, true) . Dumps::of($bare));
        self::assertSame('hunter2', $bare->value());
    }

    /** @return iterable<string, array{string, int}> */
    public static function refused(): iterable
    {
        yield 'a percent at the end' => ['a=%"%', 5];
        yield 'one hex digit' => ['a=%"%c', 6];
        yield 'a hex digit that is none' => ['a=%"%cz"', 7];
        yield 'a byte of UTF-8 written whole' => ["a=%\"\u{e9}\"", 5];
        yield 'a question mark alone' => ['a=?', 3];
        yield 'a backslash at the end' => ['a="\\', 4];
        yield 'a word after a member' => ['secret=hunter2 x', 15];
    }

    #[DataProvider('refused')]
    public function testADictionaryIsRefusedAtTheByteWhereReadingStoppedAndSaysNothingOfTheField(
        string $field,
        int $at,
    ): void {
        try {
            Structured::dictionary($field);
            self::fail('the field is read');
        } catch (StructuredError $error) {
            self::assertSame(['malformed', $at], [$error->kind, $error->at]);
            self::assertSame("the field is not written as RFC 9651 writes one, at byte {$at}", $error->getMessage());
        }
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Lunarlight\Sse\Event;
use Lunarlight\Sse\Frame;
use Lunarlight\Sse\Limits;
use Lunarlight\Sse\Parser;
use Lunarlight\Sse\Reason;
use Lunarlight\Sse\Reconnect;
use Lunarlight\Sse\SseError;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClassConstant;
use ValueError;

/**
 * The classes of `Lunarlight\Sse\`, for what the vectors do not ask: the crate's limits, the
 * events a refused chunk completed before its refusal, a resumed parser, the wait a reconnection
 * takes, what a refusal holds, what is refused before the crate is asked, and that only the
 * extension makes an event or a refusal.
 */
final class SseClassesTest extends TestCase
{
    public function testTheLimitsAreTheCrates(): void
    {
        $limits = new Limits();

        self::assertSame(
            Tables::of('sse')['LIMITS'],
            ['event' => $limits->mostEvent(), 'held' => $limits->mostHeld(), 'line' => $limits->mostLine()],
        );
    }

    public function testTheLongestWaitIsTheCrates(): void
    {
        // Read as the extension registers it, and not as the stub declares it.
        self::assertSame(
            Tables::of('sse')['MOST_RETRY'] ?? null,
            new ReflectionClassConstant(Reconnect::class, 'MOST_RETRY')->getValue(),
        );
    }

    public function testEachLimitIsSetAlone(): void
    {
        $limits = new Limits()->line(1)->event(2)->held(3);

        self::assertSame([1, 2, 3], [$limits->mostLine(), $limits->mostEvent(), $limits->mostHeld()]);
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function belowZero(): array
    {
        return [
            'a line' => [static fn(): Limits => new Limits()->line(-1), 'a limit is a count from 0, not -1'],
            'an event' => [static fn(): Limits => new Limits()->event(-1), 'a limit is a count from 0, not -1'],
            'what is held' => [static fn(): Limits => new Limits()->held(-1), 'a limit is a count from 0, not -1'],
            'a kept wait' => [
                static fn(): Reconnect => new Reconnect()->withRetry(-1),
                'a wait in milliseconds is a count from 0, not -1',
            ],
            'the caller\'s wait' => [
                static fn(): int => new Reconnect()->wait(-1),
                'a wait in milliseconds is a count from 0, not -1',
            ],
            'a frame\'s retry' => [
                static fn(): Frame => new Frame()->retry(-1),
                'a wait in milliseconds is a count from 0, not -1',
            ],
        ];
    }

    /** @param Closure(): mixed $counted */
    #[DataProvider('belowZero')]
    public function testACountBelowZeroIsAValueError(Closure $counted, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($message);
        $counted();
    }

    public function testAnEventShowsItsNameAndIdAndHandsItsDataByAMethod(): void
    {
        $events = new Parser()->feed("id: 7\nevent: note\ndata: first\ndata: second\n\ndata: plain\n\n");

        self::assertCount(2, $events);
        [$note, $plain] = $events;
        self::assertSame(['note', '7', "first\nsecond"], [$note->name, $note->id, $note->data()]);
        self::assertSame(['message', '7', 'plain'], [$plain->name, $plain->id, $plain->data()]);
        self::assertSame(['name' => 'note', 'id' => '7'], get_object_vars($note));
    }

    public function testAnEventWithNoIdHasNone(): void
    {
        [$event] = new Parser()->feed("data: x\n\n");

        self::assertNull($event->id);
    }

    public function testARefusedChunkHandsTheEventsBeforeTheRefusalOnce(): void
    {
        $parser = new Parser(new Limits()->line(8));
        $refused = self::refused(static fn(): array => $parser->feed("data: a\n\ndata: b\n\ndata: far too long\n"));

        self::assertSame(Reason::LineTooLong, $refused->reason);
        self::assertSame(
            ['a', 'b'],
            array_map(static fn(Event $event): string => $event->data(), $parser->beforeRefusal()),
        );
        self::assertSame([], $parser->beforeRefusal());

        $again = self::refused(static fn(): array => $parser->feed("data: c\n\n"));
        self::assertSame(Reason::LineTooLong, $again->reason);
        self::assertSame([], $parser->beforeRefusal());
    }

    public function testNoChunkRefusedHandsNoEvents(): void
    {
        $parser = new Parser();
        $parser->feed("data: a\n\n");

        self::assertSame([], $parser->beforeRefusal());
    }

    public function testARefusalOfAStreamSaysItsLimitAndNothingOfIt(): void
    {
        $line = self::refused(static fn(): array => new Parser(new Limits()->line(1))->feed("data: secret\n"));
        $event = self::refused(static fn(): array => new Parser(new Limits()->event(1))->feed("data: secret\n\n"));
        $held = self::refused(static fn(): array => new Parser(new Limits()->held(3))->feed("data: secret\n"));

        self::assertSame(
            [
                [Reason::LineTooLong, 1, 'line_too_long', 'the stream has a line longer than 1 byte'],
                [Reason::EventTooLarge, 1, 'event_too_large', 'the stream has an event larger than 1 byte'],
                [Reason::HeldTooMuch, 3, 'held_too_much', 'the stream asks to hold more than 3 bytes'],
            ],
            array_map(
                static fn(SseError $refused): array => [
                    $refused->reason(),
                    $refused->limit,
                    $refused->kind(),
                    $refused->getMessage(),
                ],
                [$line, $event, $held],
            ),
        );
        self::assertSame(
            [
                ['id' => 'sse.stream.line_too_long', 'arguments' => ['limit' => 1]],
                ['id' => 'sse.stream.event_too_large', 'arguments' => ['limit' => 1]],
                ['id' => 'sse.stream.held_too_much', 'arguments' => ['limit' => 3]],
            ],
            array_map(static fn(SseError $refused): ?array => $refused->said(), [$line, $event, $held]),
        );
    }

    public function testARefusalOfAnIdOrANameHasNoLimit(): void
    {
        $refusals = [
            self::refused(static fn(): Frame => new Frame()->id("a\nb")),
            self::refused(static fn(): Frame => new Frame()->id("a\0b")),
            self::refused(static fn(): Reconnect => Reconnect::resuming('caf' . "\xC3\xA9")),
            self::refused(static fn(): Frame => new Frame()->name("a\rb")),
            self::refused(static fn(): Frame => new Frame()->retry(Reconnect::MOST_RETRY + 1)),
            self::refused(static fn(): Reconnect => new Reconnect()->withRetry(Reconnect::MOST_RETRY + 1)),
        ];

        self::assertSame(
            [
                [Reason::IdBreaksLine, null, 'the id holds a line break'],
                [Reason::IdHoldsNull, null, 'the id holds NUL'],
                [Reason::IdUnsendable, null, 'the id cannot be sent back in a header'],
                [Reason::NameBreaksLine, null, 'the event name holds a line break'],
                [Reason::RetryTooLong, null, 'the retry is longer than a reader takes'],
                [Reason::RetryTooLong, null, 'the retry is longer than a reader takes'],
            ],
            array_map(
                static fn(SseError $refused): array => [$refused->reason, $refused->limit, $refused->getMessage()],
                $refusals,
            ),
        );
        self::assertSame(
            [
                'sse.frame.id_breaks_line',
                'sse.frame.id_holds_null',
                'sse.frame.id_unsendable',
                'sse.frame.name_breaks_line',
                'sse.frame.retry_too_long',
                'sse.frame.retry_too_long',
            ],
            array_map(static fn(SseError $refused): mixed => $refused->said()['id'] ?? null, $refusals),
        );
    }

    public function testAnIdThatIsNotUtf8IsNoneAHeaderCarries(): void
    {
        $refused = self::refused(static fn(): Reconnect => Reconnect::resuming("a\xFFb"));

        self::assertSame(Reason::IdUnsendable, $refused->reason);
    }

    public function testAFirstConnectionHasNoIdAndWaitsAsTheCallerSays(): void
    {
        $first = new Reconnect();

        self::assertSame(
            [null, null, null, 3000],
            [$first->lastEventId, $first->retry, $first->header(), $first->wait(3000)],
        );
    }

    public function testAKeptIdAndWaitAreSentBackAndWaited(): void
    {
        $kept = Reconnect::resuming('42')->withRetry(1500);

        self::assertSame(['42', 1500], [$kept->lastEventId, $kept->retry]);
        self::assertSame(['Last-Event-ID', '42'], $kept->header());
        self::assertSame([Reconnect::HEADER, '42'], $kept->header());
        self::assertSame(1500, $kept->wait(3000));
        self::assertSame(Reconnect::MOST_RETRY, new Reconnect()->withRetry(Reconnect::MOST_RETRY)->retry);
    }

    public function testAResumedParserCarriesTheIdItResumesFrom(): void
    {
        $parser = new Parser(null, Reconnect::resuming('41')->withRetry(10));
        [$event] = $parser->feed("data: x\n\n");

        self::assertSame('41', $event->id);
        self::assertSame(['41', 10], [$parser->reconnect()->lastEventId, $parser->reconnect()->retry]);
    }

    public function testTheStreamsEndDropsAnEventNoBlankLineCompletedAndTheIdItSet(): void
    {
        $parser = new Parser();

        self::assertSame([], $parser->feed("id: 9\nretry: 250\ndata: unfinished\n"));
        $reconnect = $parser->finish();
        self::assertSame([null, 250], [$reconnect->lastEventId, $reconnect->retry]);
    }

    public function testAFrameIsWrittenInOneOrder(): void
    {
        $frame = Frame::message("one\r\ntwo")->comment('hi')->retry(5)->id('3')->name('tick');

        self::assertSame(": hi\nretry: 5\nid: 3\nevent: tick\ndata: one\ndata: two\n\n", $frame->write());
        self::assertSame(": still here\n\n", Frame::commentOnly('still here')->write());
        self::assertSame("data:\n\n", new Frame()->data('')->write());
        self::assertSame("\n", new Frame()->write());
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        foreach ([Event::class, SseError::class] as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** The refusal `call` throws. */
    private static function refused(Closure $call): SseError
    {
        try {
            $call();
        } catch (SseError $refused) {
            return $refused;
        }
        self::fail('the call was not refused');
    }
}

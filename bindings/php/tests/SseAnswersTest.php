<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Lunarlight\Sse\Event;
use Lunarlight\Sse\Frame;
use Lunarlight\Sse\Limits;
use Lunarlight\Sse\Parser;
use Lunarlight\Sse\Reason;
use Lunarlight\Sse\Reconnect;
use Lunarlight\Sse\SseError;
use PHPUnit\Framework\TestCase;

/**
 * What each of the extension's sse classes answers, held to the value: every limit each method
 * sets, every part of an event, what a parser answers for each chunk and at the end, what a
 * reconnection keeps and sends, and each frame as it is written, each with a value no default
 * holds, so that a method that answered anything else would be told apart.
 */
final class SseAnswersTest extends TestCase
{
    public function testEachLimitIsWhatItWasSetToAndLeavesTheOthersAsTheyWere(): void
    {
        $own = new Limits();
        [$line, $event, $held] = [$own->mostLine(), $own->mostEvent(), $own->mostHeld()];
        $set = new Limits()->line(4093)->event(70_001)->held(123_457);

        self::assertSame([4093, 70_001, 123_457], [$set->mostLine(), $set->mostEvent(), $set->mostHeld()]);
        self::assertSame(
            [[4093, $event, $held], [$line, 70_001, $held], [$line, $event, 123_457]],
            array_map(
                static fn(Limits $limits): array => [$limits->mostLine(), $limits->mostEvent(), $limits->mostHeld()],
                [new Limits()->line(4093), new Limits()->event(70_001), new Limits()->held(123_457)],
            ),
        );
    }

    public function testAParserReadsWithinEachLimitItIsGiven(): void
    {
        $data = "data: 1234567\n\n";

        self::assertSame(['1234567'], self::data(new Parser(new Limits()->event(7))->feed($data)));
        self::assertSame(
            [[Reason::EventTooLarge, 6], [Reason::LineTooLong, 12], [Reason::HeldTooMuch, 11]],
            array_map(
                static function (Limits $limits) use ($data): array {
                    $refused = self::refused(new Parser($limits), $data);

                    return [$refused->reason, $refused->limit];
                },
                [new Limits()->event(6), new Limits()->line(12), new Limits()->held(11)],
            ),
        );
    }

    public function testAnEventSaysItsNameItsIdAndItsData(): void
    {
        $events = new Parser()->feed("event: tick-tock\nid: cursor-8841\ndata: alpha\ndata: beta\n\n");

        self::assertCount(1, $events);
        self::assertSame(
            ['tick-tock', 'cursor-8841', "alpha\nbeta"],
            [$events[0]->name, $events[0]->id, $events[0]->data()],
        );
    }

    public function testAnIdSetToNothingIsNone(): void
    {
        $parser = new Parser();
        [$set] = $parser->feed("id: cursor-8841\ndata: first\n\n");
        [$unset] = $parser->feed("id\ndata: second\n\n");

        self::assertSame(['cursor-8841', null], [$set->id, $unset->id]);
        self::assertNull($parser->reconnect()->lastEventId);
    }

    public function testAParserAnswersEachEventAChunkCompletesInOrder(): void
    {
        $parser = new Parser();

        self::assertSame([], $parser->feed("event: first-of-two\ndata: one"));
        self::assertSame(
            [['first-of-two', 'one'], ['message', 'two']],
            array_map(
                static fn(Event $event): array => [$event->name, $event->data()],
                $parser->feed("\n\ndata: two\n\ndata: three"),
            ),
        );
        self::assertSame(['three'], self::data($parser->feed("\n\n")));
    }

    public function testAResumedParserCarriesTheIdAndTheWaitItResumesFrom(): void
    {
        $resumed = new Parser(new Limits()->line(9), Reconnect::resuming('r-77')->withRetry(4321));
        [$event] = $resumed->feed("data: x\n\n");

        self::assertSame(['r-77', 'x'], [$event->id, $event->data()]);
        self::assertSame(['r-77', 4321], [$resumed->reconnect()->lastEventId, $resumed->reconnect()->retry]);
        self::assertSame(Reason::LineTooLong, self::refused($resumed, "data: 12345\n")->reason);
    }

    public function testTheEventsBeforeARefusalAreTheOnesTheChunkCompleted(): void
    {
        $parser = new Parser(new Limits()->line(20));
        $chunk = "event: kept-one\ndata: a1\n\nid: k-9\ndata: b2\n\ndata: far, far too long\n";
        $refused = self::refused($parser, $chunk);
        $before = $parser->beforeRefusal();

        self::assertSame([Reason::LineTooLong, 20], [$refused->reason, $refused->limit]);
        self::assertSame(
            [['kept-one', null, 'a1'], ['message', 'k-9', 'b2']],
            array_map(static fn(Event $event): array => [$event->name, $event->id, $event->data()], $before),
        );
        self::assertSame([], $parser->beforeRefusal());
    }

    public function testWhatTheNextConnectionNeedsIsWhatTheStreamSetLast(): void
    {
        $parser = new Parser();
        $parser->feed("id: e-512\nretry: 2750\ndata: x\n\nretry: 9100\n");

        foreach ([$parser->reconnect(), $parser->finish()] as $reconnect) {
            self::assertSame(['e-512', 9100], [$reconnect->lastEventId, $reconnect->retry]);
            self::assertSame(['Last-Event-ID', 'e-512'], $reconnect->header());
            self::assertSame(9100, $reconnect->wait(4500));
        }
    }

    public function testAReconnectionKeepsWhatItIsGiven(): void
    {
        $resumed = Reconnect::resuming('cursor-31337');
        $waited = $resumed->withRetry(86_400_000);

        self::assertSame(['cursor-31337', null], [$resumed->lastEventId, $resumed->retry]);
        self::assertSame(['Last-Event-ID', 'cursor-31337'], $resumed->header());
        self::assertSame(4500, $resumed->wait(4500));
        self::assertSame(['cursor-31337', 86_400_000], [$waited->lastEventId, $waited->retry]);
        self::assertSame(86_400_000, $waited->wait(4500));
        self::assertSame([null, 2750, null, 2750], [
            new Reconnect()->withRetry(2750)->lastEventId,
            new Reconnect()->withRetry(2750)->retry,
            new Reconnect()->withRetry(2750)->header(),
            new Reconnect()->withRetry(2750)->wait(4500),
        ]);
        self::assertSame(4500, new Reconnect()->wait(4500));
    }

    public function testEachFrameIsWrittenAsItIsBuilt(): void
    {
        self::assertSame("\n", new Frame()->write());
        self::assertSame("data: hello there\n\n", Frame::message('hello there')->write());
        self::assertSame(": keep-alive 17\n\n", Frame::commentOnly('keep-alive 17')->write());
        self::assertSame("data: line-a\ndata: line-b\n\n", new Frame()->data("line-a\nline-b")->write());
        self::assertSame(": note-1\n\n", new Frame()->comment('note-1')->write());
        self::assertSame("id: cur-4471\n\n", new Frame()->id('cur-4471')->write());
        self::assertSame("event: price-update\n\n", new Frame()->name('price-update')->write());
        self::assertSame("retry: 31337\n\n", new Frame()->retry(31_337)->write());
        self::assertSame(
            ": note-1\nretry: 31337\nid: cur-4471\nevent: price-update\ndata: hello there\n\n",
            Frame::message('hello there')->name('price-update')->id('cur-4471')->retry(31_337)->comment('note-1')
                ->write(),
        );
    }

    /**
     * The data of each of `events`.
     *
     * @param list<Event> $events
     * @return list<string>
     */
    private static function data(array $events): array
    {
        return array_map(static fn(Event $event): string => $event->data(), $events);
    }

    /** The refusal `parser` throws for `chunk`. */
    private static function refused(Parser $parser, string $chunk): SseError
    {
        try {
            $parser->feed($chunk);
        } catch (SseError $refused) {
            return $refused;
        }
        self::fail('the chunk was not refused');
    }
}

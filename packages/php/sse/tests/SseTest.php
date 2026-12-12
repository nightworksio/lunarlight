<?php

declare(strict_types=1);

namespace Lunarlight\Sse\Tests;

use InvalidArgumentException;
use Lunarlight\Sse\Event;
use Lunarlight\Sse\Frame;
use Lunarlight\Sse\Limits;
use Lunarlight\Sse\Parser;
use Lunarlight\Sse\Reason;
use Lunarlight\Sse\Reconnect;
use Lunarlight\Sse\SseError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class SseTest extends TestCase
{
    public function testAFrameIsWrittenAndReadBackInAnyChunks(): void
    {
        $frame = Frame::message("first line\nsecond")->id('7')->name('note');
        $written = $frame->write();
        self::assertSame("id: 7\nevent: note\ndata: first line\ndata: second\n\n", $written);
        self::assertSame($written, (string) $frame);

        $parser = new Parser();
        $events = [];
        foreach (str_split($written, 5) as $chunk) {
            $parser->feed($chunk, $events);
        }
        self::assertCount(1, $events);
        self::assertSame(['note', "first line\nsecond", '7'], [$events[0]->name, $events[0]->data(), $events[0]->id]);
        self::assertSame('7', $parser->reconnect()->lastEventId());
    }

    public function testAFrameIsBuiltWithoutChangingTheOneBefore(): void
    {
        $bare = new Frame();
        $commented = $bare->comment('still here');
        self::assertSame("\n", $bare->write());
        self::assertSame(": still here\n\n", $commented->write());
        self::assertSame(": a\n:\n: b\n\n", Frame::commentOnly("a\r\n\rb")->write());
        self::assertSame("retry: 0\n\n", $bare->retry(0)->write());
        self::assertSame(
            "retry: 9007199254740991\n\n",
            $bare->retry(Reconnect::MOST_RETRY)->write(),
        );
    }

    /** @return iterable<string, array{callable(): mixed, Reason}> */
    public static function refusals(): iterable
    {
        yield 'an id with a line feed' => [static fn() => new Frame()->id("a\nb"), Reason::IdBreaksLine];
        yield 'an id with a carriage return' => [static fn() => new Frame()->id("a\rb"), Reason::IdBreaksLine];
        yield 'an id with NUL' => [static fn() => new Frame()->id("a\0b"), Reason::IdHoldsNull];
        yield 'a name with a line feed' => [static fn() => new Frame()->name("a\nb"), Reason::NameBreaksLine];
        yield 'a name with a carriage return' => [static fn() => new Frame()->name("a\rb"), Reason::NameBreaksLine];
        yield 'a retry past the longest' => [
            static fn() => new Frame()->retry(Reconnect::MOST_RETRY + 1), Reason::RetryTooLong,
        ];
        yield 'a kept id with a line feed' => [static fn() => Reconnect::resuming("a\nb"), Reason::IdBreaksLine];
        yield 'a kept id with a carriage return' => [static fn() => Reconnect::resuming("a\rb"), Reason::IdBreaksLine];
        yield 'a kept id with NUL' => [static fn() => Reconnect::resuming("a\0b"), Reason::IdHoldsNull];
        yield 'a kept id with NUL, then a line feed' => [
            static fn() => Reconnect::resuming("\0\n"),
            Reason::IdBreaksLine,
        ];
        yield 'a kept id with a space at its end' => [static fn() => Reconnect::resuming('7 '), Reason::IdUnsendable];
        yield 'a kept id with a space first' => [static fn() => Reconnect::resuming(' 7'), Reason::IdUnsendable];
        yield 'a kept id with a control' => [static fn() => Reconnect::resuming("a\x01b"), Reason::IdUnsendable];
        yield 'a kept id with a tab at its end' => [static fn() => Reconnect::resuming("a\tb\t"), Reason::IdUnsendable];
        yield 'a kept id past ASCII' => [static fn() => Reconnect::resuming("caf\u{e9}"), Reason::IdUnsendable];
        yield 'a kept id with a delete' => [static fn() => Reconnect::resuming("a\x7F"), Reason::IdUnsendable];
        yield 'a kept wait past the longest' => [
            static fn() => new Reconnect()->withRetry(Reconnect::MOST_RETRY + 1), Reason::RetryTooLong,
        ];
    }

    /** @param callable(): mixed $made */
    #[DataProvider('refusals')]
    public function testWhatWouldStartAFieldOfItsOwnIsRefused(callable $made, Reason $reason): void
    {
        try {
            $made();
            self::fail('it was taken');
        } catch (SseError $error) {
            self::assertSame([$reason, $reason->value, null], [$error->reason, $error->kind, $error->limit]);
        }
    }

    public function testANegativeWaitIsNoWait(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Frame()->retry(-1);
    }

    public function testANegativeKeptWaitIsNoWait(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Reconnect()->withRetry(-1);
    }

    public function testANegativeLimitIsNoLimit(): void
    {
        $this->expectException(InvalidArgumentException::class);
        new Limits()->event(-1);
    }

    public function testTheLimitsDefaultToSixteenAndThirtyTwoMebibytes(): void
    {
        $limits = new Limits();
        $most = static fn(Limits $limits): array => [$limits->mostLine(), $limits->mostEvent(), $limits->mostHeld()];
        self::assertSame([16_777_216, 16_777_216, 33_554_432], $most($limits));
        self::assertSame([1, 2, 3], $most($limits->line(1)->event(2)->held(3)));
        self::assertSame([16_777_216, 2, 33_554_432], $most($limits->event(2)));
        foreach ([[-1, 0, 0], [0, -1, 0], [0, 0, -1]] as [$line, $event, $held]) {
            try {
                $limits->line($line)->event($event)->held($held);
                self::fail('a negative limit was taken');
            } catch (InvalidArgumentException) {
                $this->addToAssertionCount(1);
            }
        }
    }

    public function testAFirstConnectionHasNoIdAndWaitsAsTheCallerSays(): void
    {
        $first = new Reconnect();
        self::assertNull($first->lastEventId());
        self::assertNull($first->header());
        self::assertNull($first->retry());
        self::assertSame(3000, $first->wait(3000));
    }

    public function testAKeptIdIsSentBackAndAnAskedWaitIsWaited(): void
    {
        $kept = Reconnect::resuming('42')->withRetry(1500);
        self::assertSame(['Last-Event-ID', '42'], $kept->header());
        self::assertSame('42', $kept->lastEventId());
        self::assertSame(1500, $kept->retry());
        self::assertSame(1500, $kept->wait(3000));
        self::assertSame(Reconnect::MOST_RETRY, new Reconnect()->withRetry(Reconnect::MOST_RETRY)->retry());
    }

    public function testAnIdNoHeaderCarriesIsKeptByItsEventAndNotForTheNextConnection(): void
    {
        $parser = new Parser(new Limits(), Reconnect::resuming("a\tb"));
        $events = [];
        $parser->feed("id: 7 8\n\nid: 9 \ndata: a\n\n", $events);
        self::assertSame('9 ', $events[0]->id);
        self::assertSame(['Last-Event-ID', '7 8'], $parser->finish()->header());
    }

    public function testAResumedParserCarriesTheIdAndTheWait(): void
    {
        $parser = new Parser(new Limits(), Reconnect::resuming('9')->withRetry(10));
        $events = [];
        $parser->feed("data: a\n\n", $events);
        self::assertSame('9', $events[0]->id);
        self::assertSame(10, $parser->finish()->retry());
    }

    public function testARefusedStreamIsReadNoFurtherAndSaysTheSameEachTime(): void
    {
        $parser = new Parser(new Limits()->line(4)->event(100)->held(100));
        $events = [];
        $parser->feed("data\n\n", $events);
        try {
            $parser->feed("data: 12345\n\ndata\n\n", $events);
            self::fail('the line was taken');
        } catch (SseError $error) {
            self::assertSame([Reason::LineTooLong, 'line_too_long', 4], [$error->reason, $error->kind, $error->limit]);
            self::assertSame('the stream has a line longer than 4 bytes', $error->getMessage());
        }
        self::assertCount(1, $events);
        try {
            $parser->feed("data\n\n", $events);
            self::fail('the refused stream was read on');
        } catch (SseError $again) {
            self::assertSame([Reason::LineTooLong, 4], [$again->reason, $again->limit]);
        }
        self::assertCount(1, $events);
        self::assertSame(
            ['pending_bytes' => 0, 'data_bytes' => 0, 'refused' => 'line_too_long'],
            array_intersect_key(
                $parser->__debugInfo(),
                ['pending_bytes' => 0, 'data_bytes' => 0, 'refused' => 0],
            ),
        );
    }

    public function testEachReasonSaysWhatItMeansWithItsLimit(): void
    {
        self::assertSame('the stream has an event larger than 5 bytes', Reason::EventTooLarge->says(5));
        self::assertSame('the stream asks to hold more than 6 bytes', Reason::HeldTooMuch->says(6));
        self::assertSame('the id holds a line break', Reason::IdBreaksLine->says(0));
        self::assertSame('the id holds NUL', Reason::IdHoldsNull->says(0));
        self::assertSame('the event name holds a line break', Reason::NameBreaksLine->says(0));
        self::assertSame('the retry is longer than a reader takes', Reason::RetryTooLong->says(0));
        self::assertSame('the id holds NUL', new SseError(Reason::IdHoldsNull)->getMessage());
    }

    public function testADumpShowsHowLongTheDataIsAndNeverWhatItSays(): void
    {
        $event = new Event('note', 'sk_live_secret', '7');
        self::assertSame(['name' => 'note', 'id' => '7', 'data_bytes' => 14], $event->__debugInfo());
        $frame = Frame::message('sk_live_secret')->comment('token')->id('7')->name('note')->retry(5);
        self::assertSame(
            ['name' => 'note', 'id' => '7', 'retry' => 5, 'data_bytes' => 14, 'comment_bytes' => 5],
            $frame->__debugInfo(),
        );
        self::assertSame(
            ['name' => null, 'id' => null, 'retry' => null, 'data_bytes' => null, 'comment_bytes' => null],
            new Frame()->__debugInfo(),
        );
        $parser = new Parser();
        $events = [];
        $parser->feed('data: sk_live_secret', $events);
        foreach ([$event, $frame, $parser] as $held) {
            self::assertStringNotContainsString('sk_live_secret', print_r($held, true));
            self::assertStringNotContainsString('sk_live_secret', var_export($held, true));
        }
        self::assertSame(20, $parser->__debugInfo()['pending_bytes']);
    }
}

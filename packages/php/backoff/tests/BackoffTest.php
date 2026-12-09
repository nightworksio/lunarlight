<?php

declare(strict_types=1);

namespace Lunarlight\Backoff\Tests;

use LogicException;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ValueError;

/** What the vectors do not ask: the bounds Rust's types hold, the host's draw, and the longest waits. */
final class BackoffTest extends TestCase
{
    public function testTheStandardWaitsASecondToAMinuteJittered(): void
    {
        $standard = Backoff::standard();
        $trip = new Trip(2, new Backoff(10_000, 40_000, false), 5_000);
        self::assertSame([1000, 60_000, true], [$standard->first, $standard->longest, $standard->jitter]);
        $plain = new Backoff(1000, 60_000, false);
        self::assertSame([1000, 8000, 60_000], [$plain->wait(0, null), $plain->wait(3, null), $plain->wait(9, null)]);
        self::assertSame(1500, $standard->wait(1, 32_768));
        self::assertSame(3000, $standard->wait(2, 32_768));
    }

    public function testTheLongestWaitsAreWorkedOutWithoutOverflow(): void
    {
        $most = Backoff::MOST;
        self::assertSame($most - ($most >> 16) - 1, Draw::share($most, 0xFFFF));
        self::assertSame(intdiv($most, 2), Draw::share($most, 0x8000));
        $longest = new Backoff($most, $most, true);
        self::assertSame($most, $longest->wait(0, null));
        self::assertSame(intdiv($most, 2) + Draw::share(intdiv($most, 2), 0xFFFF), $longest->wait(31, 0xFFFF));
        self::assertSame($most, (new Backoff(2, $most, false))->wait(Backoff::MOST_FAILURES, null));
        self::assertSame(1 << 31, (new Backoff(1, $most, false))->wait(31, null));
        self::assertSame($most, (new Backoff(1, $most, false))->wait(32, null));
        self::assertSame($most - 1, (new Backoff(intdiv($most, 2), $most, false))->wait(1, null));
        self::assertSame(0, (new Backoff(0, 0, true))->wait(5, 1));
        self::assertSame($most, self::percent(100)->spread($most, 0xFFFF));
        self::assertSame(0, self::percent(100)->spread($most, 0));
        self::assertSame($most - intdiv($most, 10), Jitter::tenth()->spread($most, 0));
    }

    public function testAJitterIsAShareFromNoneToAll(): void
    {
        self::assertSame(10, Jitter::tenth()->get());
        self::assertSame(0, self::percent(0)->get());
        self::assertNull(Jitter::percent(-1));
        self::assertNull(Jitter::percent(101));
        self::assertSame(1000, self::percent(0)->spread(1000, 0xFFFF));
    }

    public function testASpreadIsWorkedOutInEveryOneOfItsBits(): void
    {
        // A spread of 100,000 has multiples of 32,768 and a part left of them; one of 1 is odd.
        self::assertSame(1_000_000, Jitter::tenth()->spread(1_000_000, 0x8000));
        self::assertSame(1_099_996, Jitter::tenth()->spread(1_000_000, 0xFFFF));
        self::assertSame(10, Jitter::tenth()->spread(10, 0xFFFF));
        self::assertSame(9, Jitter::tenth()->spread(10, 0));
    }

    /** @return iterable<string, array{callable(): mixed, string}> */
    public static function refused(): iterable
    {
        yield 'a negative first' => [
            static fn(): Backoff => new Backoff(-1, 1, false),
            'the first wait is a count of milliseconds from 0 to 9007199254740991, not -1',
        ];
        yield 'a longest past the most' => [
            static fn(): Backoff => new Backoff(1, Backoff::MOST + 1, false),
            'the longest wait is a count of milliseconds from 0 to 9007199254740991, not 9007199254740992',
        ];
        yield 'negative failures' => [
            static fn(): int => Backoff::standard()->wait(-1, null),
            'the failures in a row are a count from 0 to 4294967295, not -1',
        ];
        yield 'failures past 32 bits' => [
            static fn(): int => Backoff::standard()->wait(Backoff::MOST_FAILURES + 1, null),
            'not 4294967296',
        ];
        yield 'a draw past 16 bits' => [
            static fn(): int => Backoff::standard()->wait(0, 0x1_0000),
            'a draw is a number from 0 to 65535, not 65536',
        ];
        yield 'a draw past 16 bits with no jitter' => [
            static fn(): int => (new Backoff(1, 1, false))->wait(0, 0x1_0000),
            'not 65536',
        ];
        yield 'a negative draw' => [static fn(): int => Draw::share(1, -1), 'not -1'];
        yield 'a negative whole' => [static fn(): int => Draw::share(-1, 0), 'the whole is a count'];
        yield 'a negative wait' => [static fn(): int => Jitter::tenth()->spread(-1, 0), 'the wait is a count'];
        yield 'a wait past the most' => [
            static fn(): int => Jitter::tenth()->spread(Backoff::MOST + 1, 0),
            'not 9007199254740992',
        ];
        yield 'a jitter draw past 16 bits' => [static fn(): int => Jitter::tenth()->spread(1, 0x1_0000), 'not 65536'];
        $standard = Backoff::standard();
        $trip = new Trip(2, new Backoff(10_000, 40_000, false), 5_000);
        yield 'negative failures to open a breaker' => [
            static fn(): Trip => new Trip(-1, $standard, 1),
            'the failures that open a breaker are a count from 0 to 4294967295, not -1',
        ];
        yield 'failures to open a breaker past 32 bits' => [
            static fn(): Trip => new Trip(0x1_0000_0000, $standard, 1),
            'not 4294967296',
        ];
        yield 'a negative trial' => [
            static fn(): Trip => new Trip(1, $standard, -1),
            'a trial is a count of milliseconds',
        ];
        yield 'a negative named wait' => [
            static fn(): Outcome => Outcome::throttled(-1),
            'the wait a rate limit names is a count',
        ];
        yield 'a hash past 32 bits' => [
            static fn(): Target => Target::hashed(0x1_0000_0000),
            "a target's hash is a number from 0 to 4294967295, not 4294967296",
        ];
        yield 'a negative hash' => [static fn(): Target => Target::hashed(-1), 'not -1'];
        yield 'a settled draw past 16 bits' => [
            static fn(): Breaker => Breaker::closed()->settle(
                $trip,
                Breaker::closed()->admit($trip, 0),
                Outcome::answered(),
                0,
                0x1_0000,
            ),
            'a draw is a number from 0 to 65535',
        ];
    }

    /** @param callable(): mixed $call */
    #[DataProvider('refused')]
    public function testWhatRustsTypesHoldIsRefused(callable $call, string $said): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($said);
        $call();
    }

    private static function percent(int $percent): Jitter
    {
        return Jitter::percent($percent) ?? throw new LogicException("{$percent} is a share");
    }
}

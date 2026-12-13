<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use DateTimeZone;
use Exception;
use Lunarlight\Clock\Clock;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Clock\SystemClock;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ReflectionNamedType;
use Throwable;
use TypeError;
use ValueError;

/**
 * `Clock`, `SystemClock` and `StoppedClock` of `Lunarlight\Clock\`: the host's clock tells its
 * time in UTC, a stopped clock the time it was set to until it is set or moved, to the
 * microsecond, and a clock of the application's own is one by implementing the interface.
 */
final class ClockClassesTest extends TestCase
{
    public function testTheMachineTellsTheTimeInUtc(): void
    {
        $before = microtime(true);
        $now = new SystemClock()->now();
        self::assertSame('+00:00', $now->getTimezone()->getName());
        self::assertGreaterThanOrEqual((int) $before, $now->getTimestamp());
        self::assertLessThanOrEqual(microtime(true), (float) $now->format('U.u'));
    }

    public function testAStoppedClockTellsTheTimeItWasSetToAndStandsStill(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T09:00:00.75+01:00'));
        self::assertSame('2027-01-15T08:00:00.750000+00:00', $clock->now()->format('Y-m-d\TH:i:s.uP'));
        self::assertEquals($clock->now(), $clock->now());
        self::assertNotSame($clock->now(), $clock->now());
        $clock->set(new DateTimeImmutable('2000-02-29T12:00:00Z'));
        self::assertSame('2000-02-29T12:00:00.000000+00:00', $clock->now()->format('Y-m-d\TH:i:s.uP'));
    }

    public function testItIsMovedForwardsAndBackByMilliseconds(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.999Z'));
        $clock->advance(2);
        self::assertSame('2027-01-15T08:00:01.001000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->advance(-1002);
        self::assertSame('2027-01-15T07:59:59.999000', $clock->now()->format('Y-m-d\TH:i:s.u'));
    }

    public function testATimeBefore1970KeepsItsFraction(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('1969-12-31T23:59:59.25', new DateTimeZone('UTC')));
        self::assertSame('1969-12-31T23:59:59.250000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->advance(-250);
        self::assertSame('1969-12-31T23:59:59.000000', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->advance(-1250);
        self::assertSame('1969-12-31T23:59:57.750000', $clock->now()->format('Y-m-d\TH:i:s.u'));
    }

    public function testItTellsEveryInstantTheEnginesRead(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('9999-12-30T22:00:00.999999Z'));
        self::assertSame('9999-12-30T22:00:00.999999', $clock->now()->format('Y-m-d\TH:i:s.u'));
        $clock->set(new DateTimeImmutable('-9999-01-02T01:59:59Z'));
        self::assertSame('-9999-01-02T01:59:59.000000', $clock->now()->format('Y-m-d\TH:i:s.u'));
    }

    /** @return iterable<string, array{Closure(StoppedClock): void, class-string<Throwable>, string}> */
    public static function refusals(): iterable
    {
        yield 'a date after the last instant' => [
            static function (StoppedClock $clock): void {
                $clock->set(new DateTimeImmutable('9999-12-30T22:00:01Z'));
            },
            TypeError::class,
            'the date is outside the years the engine reads',
        ];
        yield 'a date before the first instant' => [
            static function (StoppedClock $clock): void {
                $clock->set(new DateTimeImmutable('-9999-01-02T01:59:58Z'));
            },
            TypeError::class,
            'the date is outside the years the engine reads',
        ];
        yield 'nothing' => [
            static function (StoppedClock $clock): void {
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                $clock->set(null);
            },
            TypeError::class,
            'a DateTimeInterface was expected',
        ];
        yield 'what is no date' => [
            static function (StoppedClock $clock): void {
                // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
                $clock->set('2027-01-15');
            },
            TypeError::class,
            'a DateTimeInterface was expected',
        ];
        yield 'a move past the year 9999' => [
            static function (StoppedClock $clock): void {
                $clock->advance(PHP_INT_MAX);
            },
            ValueError::class,
            'the time is outside the years the engine reads',
        ];
        yield 'a move before the year -9999' => [
            static function (StoppedClock $clock): void {
                $clock->advance(PHP_INT_MIN);
            },
            ValueError::class,
            'the time is outside the years the engine reads',
        ];
    }

    /**
     * @param Closure(StoppedClock): void $refused
     * @param class-string<Throwable> $class
     */
    #[DataProvider('refusals')]
    public function testWhatItCannotTellIsRefusedAndItTellsTheTimeItTold(
        Closure $refused,
        string $class,
        string $message,
    ): void {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15T08:00:00.5Z'));
        try {
            $refused($clock);
            self::fail('it was taken');
        } catch (Throwable $thrown) {
            self::assertSame($class, $thrown::class);
            self::assertSame($message, $thrown->getMessage());
        }
        self::assertSame('2027-01-15T08:00:00.500000', $clock->now()->format('Y-m-d\TH:i:s.u'));
    }

    public function testAClockIsMadeOfADateAlone(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a DateTimeInterface was expected');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        new StoppedClock(null);
    }

    public function testBothClocksAreClocksThatTellADateTimeImmutable(): void
    {
        $interface = new ReflectionClass(Clock::class);
        self::assertTrue($interface->isInterface());
        $returned = $interface->getMethod('now')->getReturnType();
        self::assertInstanceOf(ReflectionNamedType::class, $returned);
        self::assertSame(DateTimeImmutable::class, $returned->getName());
        self::assertFalse($returned->allowsNull());
        foreach ([SystemClock::class, StoppedClock::class] as $class) {
            $reflected = new ReflectionClass($class);
            self::assertTrue($reflected->isFinal(), $class);
            self::assertSame([Clock::class], $reflected->getInterfaceNames(), $class);
        }
    }

    public function testAClockOfTheApplicationsIsOneByImplementingTheInterface(): void
    {
        $clock = new class implements Clock {
            public function now(): DateTimeImmutable
            {
                return new DateTimeImmutable('@0');
            }
        };
        self::assertSame('0', self::told($clock)->format('U'));
        $stopped = new StoppedClock(new DateTimeImmutable('2027-01-15Z'));
        self::assertSame('2027-01-15', self::told($stopped)->format('Y-m-d'));
    }

    public function testAClockIsNeitherSerialisedNorGivenProperties(): void
    {
        $clock = new StoppedClock(new DateTimeImmutable('2027-01-15Z'));
        try {
            serialize($clock);
            self::fail('it was serialised');
        } catch (Exception $refused) {
            self::assertStringContainsString('is not allowed', $refused->getMessage());
        }
        self::assertSame([], get_object_vars($clock));
    }

    /** What a component told the time by `clock` is told. */
    private static function told(Clock $clock): DateTimeImmutable
    {
        return $clock->now();
    }
}

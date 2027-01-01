<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use DateTimeImmutable;
use Lunarlight\Backoff\Admission;
use Lunarlight\Backoff\AdmissionKind;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Bucket;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\OutcomeKind;
use Lunarlight\Backoff\Rate;
use Lunarlight\Backoff\Taken;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use Lunarlight\Backoff\Turn;
use Lunarlight\Backoff\UnreadableBreaker;
use Lunarlight\Backoff\UnreadableBucket;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Tests\Support\Stopped;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use stdClass;
use Throwable;
use TypeError;
use UnexpectedValueException;
use ValueError;

/**
 * The classes of `Lunarlight\Backoff\`: the crate's constants, the bounds every wait, draw and
 * count is held to, a breaker and a bucket told the time by the extension's clock, by one of
 * PSR-20 and by PHP's own, how a kept one is read and written, and what only the extension makes.
 */
final class BackoffClassesTest extends TestCase
{
    /** 2027-01-15T08:00:00Z, in milliseconds since 1970. */
    private const int AT = 1_800_000_000_000;

    public function testTheConstantsAreTheCrates(): void
    {
        $tables = Tables::of('backoff');
        self::assertSame(
            $tables['ADMISSION_KINDS'] ?? null,
            array_map(static fn(AdmissionKind $kind): string => $kind->value, AdmissionKind::cases()),
        );
        self::assertSame(
            $tables['OUTCOMES'] ?? null,
            array_map(static fn(OutcomeKind $kind): string => $kind->value, OutcomeKind::cases()),
        );
        self::assertSame($tables['MOST_INSTANT_MS'] ?? null, Breaker::MOST_INSTANT);
        $standard = Trip::standard();
        self::assertSame($tables['STANDARD_TRIP'] ?? null, [
            'failures' => $standard->failures,
            'first_ms' => $standard->pause->first,
            'jitter' => $standard->pause->jitter,
            'longest_ms' => $standard->pause->longest,
            'trial_ms' => $standard->trial,
        ]);
        self::assertSame(1_800_000, $standard->longest());
    }

    public function testAWaitDoublesUpToTheLongestAndAJitteredOneFallsWithinHalf(): void
    {
        $backoff = new Backoff(1000, 60_000);
        // Made with no jitter named, it is not jittered: a draw does not move its wait.
        self::assertSame([1000, 60_000, false], [$backoff->first, $backoff->longest, $backoff->jitter]);
        self::assertSame([1000, 8000, 60_000], [$backoff->wait(0), $backoff->wait(3), $backoff->wait(9)]);
        self::assertSame(4000, $backoff->wait(2, 0));
        self::assertTrue(new Backoff(1000, 60_000, true)->jitter);
        $standard = Backoff::standard();
        self::assertSame([1000, 60_000, true], [$standard->first, $standard->longest, $standard->jitter]);
        self::assertSame([3000, 4000, 2000], [$standard->wait(2, 32_768), $standard->wait(2), $standard->wait(2, 0)]);
        self::assertSame(5000, new Backoff(5000, 1000)->wait(4));
        self::assertSame(Backoff::MOST, new Backoff(Backoff::MOST, 0)->wait(Backoff::MOST_FAILURES));
        self::assertSame(500, Draw::share(1000, 32_768));
        self::assertSame(999, Draw::share(1000, 65_535));
    }

    public function testAJitterMovesAWaitByAShareOfItEitherWay(): void
    {
        self::assertSame(10, Jitter::tenth()->percent);
        self::assertSame([900, 1000, 1099], array_map(
            static fn(int $draw): int => Jitter::tenth()->spread(1000, $draw),
            [0, 32_768, 65_535],
        ));
        self::assertSame(100, Jitter::percent(100)?->percent);
        self::assertSame(1000, Jitter::percent(0)?->spread(1000, 65_535));
        self::assertNull(Jitter::percent(101));
        self::assertNull(Jitter::percent(-1));
        self::assertNull(Jitter::percent(356));
    }

    /** @return iterable<string, array{Closure(): mixed, string}> */
    public static function refusals(): iterable
    {
        $most = Backoff::MOST;
        $past = $most + 1;
        yield 'a first wait below 0' => [
            static fn(): Backoff => new Backoff(-1, 0),
            "the first wait is a count of milliseconds from 0 to {$most}, not -1",
        ];
        yield 'a longest wait past the most' => [
            static fn(): Backoff => new Backoff(0, $past),
            "the longest wait is a count of milliseconds from 0 to {$most}, not {$past}",
        ];
        yield 'failures below 0' => [
            static fn(): int => Backoff::standard()->wait(-1),
            'the failures in a row is a count from 0 to 4294967295, not -1',
        ];
        yield 'failures past 32 bits' => [
            static fn(): int => Backoff::standard()->wait(4_294_967_296),
            'the failures in a row is a count from 0 to 4294967295, not 4294967296',
        ];
        yield 'a draw past 16 bits' => [
            static fn(): int => Backoff::standard()->wait(0, 65_536),
            'a draw is a number from 0 to 65535, not 65536',
        ];
        yield 'a draw below 0' => [
            static fn(): int => Jitter::tenth()->spread(1, -1),
            'a draw is a number from 0 to 65535, not -1',
        ];
        yield 'a jittered wait past the most' => [
            static fn(): int => Jitter::tenth()->spread($past, 0),
            "the wait is a count of milliseconds from 0 to {$most}, not {$past}",
        ];
        yield 'a whole below 0' => [
            static fn(): int => Draw::share(-1, 0),
            "the whole is a count of milliseconds from 0 to {$most}, not -1",
        ];
        yield 'a draw of a share past 16 bits' => [
            static fn(): int => Draw::share(0, 65_536),
            'a draw is a number from 0 to 65535, not 65536',
        ];
        yield 'a hash past 32 bits' => [
            static fn(): Target => Target::hashed(4_294_967_296),
            "a target's hash is a number from 0 to 4294967295, not 4294967296",
        ];
        yield 'a hash below 0' => [
            static fn(): Target => Target::hashed(-1),
            "a target's hash is a number from 0 to 4294967295, not -1",
        ];
        yield 'failures that open a breaker below 0' => [
            static fn(): Trip => new Trip(-1, Backoff::standard(), 0),
            'the failures that open a breaker is a count from 0 to 4294967295, not -1',
        ];
        yield 'a trial past the most' => [
            static fn(): Trip => new Trip(0, Backoff::standard(), $past),
            "a trial is a count of milliseconds from 0 to {$most}, not {$past}",
        ];
        yield 'a wait a rate limit names below 0' => [
            static fn(): Outcome => Outcome::throttled(-1),
            "the wait a rate limit names is a count of milliseconds from 0 to {$most}, not -1",
        ];
        yield 'a draw a breaker settles with past 16 bits' => [
            static function (): Breaker {
                $trip = Trip::standard();
                $admission = Breaker::closed()->admit($trip);

                return $admission->breaker->settle($trip, $admission, Outcome::answered(), null, 65_536);
            },
            'a draw is a number from 0 to 65535, not 65536',
        ];
        yield 'an interval below 0' => [
            static fn(): Rate => new Rate(-1),
            "an interval is a count of milliseconds from 0 to {$most}, not -1",
        ];
        yield 'a burst past 32 bits' => [
            static fn(): Rate => new Rate(1, 4_294_967_296),
            'a burst is a count from 0 to 4294967295, not 4294967296',
        ];
        yield 'a cost taken below 0' => [
            static fn(): Taken => Bucket::full()->take(new Rate(1), null, -1),
            'a cost is a count from 0 to 4294967295, not -1',
        ];
        yield 'a cost asked about below 0' => [
            static fn(): Taken => Bucket::full()->peek(new Rate(1), null, -1),
            'a cost is a count from 0 to 4294967295, not -1',
        ];
        yield 'a cost given back past 32 bits' => [
            static fn(): Bucket => Bucket::full()->giveBack(new Rate(1), 4_294_967_296),
            'a cost is a count from 0 to 4294967295, not 4294967296',
        ];
    }

    /** @param Closure(): mixed $refused */
    #[\PHPUnit\Framework\Attributes\DataProvider('refusals')]
    public function testWhatIsOutOfItsBoundsIsRefused(Closure $refused, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($message);
        $refused();
    }

    public function testATargetIsTheHashOfItsUtf8(): void
    {
        self::assertSame(2_166_136_261, Target::of('')->hash);
        self::assertSame(0xE40C_292C, Target::of('a')->hash);
        self::assertSame(0x1E9D_E8C1, Target::of('é')->hash);
        // A piece that is no UTF-8 is read as U+FFFD, as a text of every other language is.
        self::assertSame(Target::of("\u{FFFD}")->hash, Target::of("\xFF")->hash);
        self::assertSame([0, Target::MOST], [Target::hashed(0)->hash, Target::hashed(Target::MOST)->hash]);
    }

    public function testATripIsWhatItWasMadeOf(): void
    {
        $pause = new Backoff(10, 40);
        $trip = new Trip(3, $pause, 5);
        self::assertSame([3, 10, 40, 5], [$trip->failures, $trip->pause->first, $trip->pause->longest, $trip->trial]);
        self::assertSame(40, $trip->longest());
        self::assertSame(50, new Trip(0, new Backoff(50, 40), 0)->longest());
    }

    public function testAnOutcomeSaysWhatARequestCameTo(): void
    {
        self::assertSame([OutcomeKind::Answered, null, null], self::told(Outcome::answered()));
        self::assertSame([OutcomeKind::Untold, null, null], self::told(Outcome::untold()));
        self::assertSame([OutcomeKind::Failed, null, null], self::told(Outcome::failed()));
        self::assertSame(
            [OutcomeKind::Failed, Target::of('a')->hash, null],
            self::told(Outcome::failed(Target::of('a'))),
        );
        self::assertSame([OutcomeKind::Failed, Target::of('b')->hash, null], self::told(Outcome::failedAbout('b')));
        self::assertSame([OutcomeKind::Throttled, null, null], self::told(Outcome::throttled()));
        self::assertSame([OutcomeKind::Throttled, null, 5], self::told(Outcome::throttled(5)));
    }

    public function testABreakerOpensPausesAndClosesAsTheExtensionsClockMoves(): void
    {
        $trip = new Trip(2, new Backoff(30_000, 1_800_000), 60_000);
        $clock = self::at(self::AT);
        $breaker = Breaker::closed();
        foreach (['a.example', 'b.example'] as $site) {
            $admission = $breaker->admit($trip, $clock);
            self::assertSame([AdmissionKind::Closed, null, true], self::asked($admission));
            $breaker = $admission->breaker->settle($trip, $admission, Outcome::failedAbout($site), $clock);
        }
        self::assertSame([2, 1, self::AT + 30_000, null], self::kept($breaker));
        self::assertSame(Target::of('b.example')->hash, $breaker->target?->hash);
        self::assertSame([AdmissionKind::Open, self::AT + 30_000, false], self::asked($breaker->admit($trip, $clock)));

        $clock->advance(30_000);
        $trial = $breaker->admit($trip, $clock);
        self::assertSame([AdmissionKind::Trial, self::AT + 90_000, true], self::asked($trial));
        $held = $trial->breaker;
        self::assertSame(self::AT + 90_000, $held->trialUntil);
        self::assertSame([AdmissionKind::Trying, self::AT + 90_000, false], self::asked($held->admit($trip, $clock)));
        self::assertEquals(Breaker::closed(), $held->settle($trip, $trial, Outcome::answered(), $clock));
        // An admission that refused the request changes nothing.
        $refused = $held->admit($trip, $clock);
        self::assertSame($held->toArray(), $held->settle($trip, $refused, Outcome::answered(), $clock)->toArray());
    }

    public function testABreakerIsToldTheTimeByAClockOfPsr20OrByPhpsOwn(): void
    {
        $trip = new Trip(1, new Backoff(1000, 1000), 1);
        $admission = Breaker::closed()->admit($trip);
        $open = $admission->breaker->settle($trip, $admission, Outcome::failed(), Stopped::at('2027-01-15T08:00:00Z'));
        self::assertSame(self::AT + 1000, $open->openUntil);
        self::assertSame(AdmissionKind::Open, $open->admit($trip, Stopped::at('2027-01-15T08:00:00.999Z'))->kind);
        self::assertSame(AdmissionKind::Trial, $open->admit($trip, Stopped::at('2027-01-15T08:00:01Z'))->kind);
        // PHP's own clock is long past a pause that ended in 2020's first second.
        $past = $admission->breaker->settle($trip, $admission, Outcome::failed(), Stopped::at('2020-01-01T00:00:00Z'));
        $now = (int) (microtime(true) * 1000);
        $trial = $past->admit($trip);
        self::assertSame(AdmissionKind::Trial, $trial->kind);
        self::assertGreaterThanOrEqual($now + 1, $trial->until);
        // An instant before 1970 is 1970.
        $early = Breaker::closed()->admit($trip, Stopped::at('1969-12-31T23:59:59Z'));
        $failed = $early->breaker->settle($trip, $early, Outcome::failed(), self::at(-5000));
        self::assertSame(1000, $failed->openUntil);
    }

    public function testWhatIsNoClockIsRefused(): void
    {
        $trip = Trip::standard();
        $breaker = Breaker::closed();
        $admission = $breaker->admit($trip);
        $untold = Outcome::untold();
        $rate = new Rate(1);
        $asked = [
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'admit' => static fn(mixed $clock): object => $breaker->admit($trip, $clock),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'settle' => static fn(mixed $clock): object => $breaker->settle($trip, $admission, $untold, $clock),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'take' => static fn(mixed $clock): object => Bucket::full()->take($rate, $clock),
            // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
            'peek' => static fn(mixed $clock): object => Bucket::full()->peek($rate, $clock),
        ];
        foreach ($asked as $what => $tell) {
            foreach ([new DateTimeImmutable(), '2027-01-15T08:00:00Z', new stdClass()] as $clock) {
                try {
                    $tell($clock);
                    self::fail("{$what} was told the time by what is no clock");
                } catch (TypeError $refused) {
                    self::assertSame(
                        'a Lunarlight\\Clock\\Clock or a Psr\\Clock\\ClockInterface was expected',
                        $refused->getMessage(),
                        $what,
                    );
                }
            }
        }
    }

    public function testAKeptBreakerIsReadAndWrittenAsEveryLanguageKeepsIt(): void
    {
        $kept = [
            'failures' => 5,
            'trips' => 2,
            'open_until_ms' => Breaker::MOST_INSTANT,
            'trial_until_ms' => null,
            'target' => Target::MOST,
        ];
        $breaker = Breaker::fromArray($kept);
        self::assertSame($kept, $breaker->toArray());
        self::assertSame($kept, $breaker->jsonSerialize());
        self::assertSame(json_encode($kept), json_encode($breaker));
        self::assertSame([5, 2, Breaker::MOST_INSTANT, null], self::kept($breaker));
        // An instant past the latest year a date holds is answered as it is kept.
        $open = $breaker->admit(Trip::standard(), self::at(self::AT));
        self::assertSame([AdmissionKind::Open, Breaker::MOST_INSTANT, false], self::asked($open));
        self::assertNull(Breaker::closed()->target);
        self::assertSame(
            ['failures' => 0, 'trips' => 0, 'open_until_ms' => null, 'trial_until_ms' => null, 'target' => null],
            Breaker::closed()->toArray(),
        );
    }

    /** @return iterable<string, array{mixed, string}> */
    public static function unreadableBreakers(): iterable
    {
        $most = Breaker::MOST_INSTANT;
        yield 'no array' => ['{}', 'a kept breaker is an object'];
        yield 'nothing' => [null, 'a kept breaker is an object'];
        yield 'a list' => [[0, 0], 'a kept breaker is an object'];
        yield 'members it does not hold' => [
            ['failures' => 0, 'trips' => 0, 'seen' => 1, 7 => 2],
            'a kept breaker holds failures, trips, open_until_ms, trial_until_ms and target alone',
        ];
        yield 'no failures' => [['trips' => 0], 'a kept breaker holds its failures'];
        yield 'failures that are null' => [['failures' => null, 'trips' => 0], 'a kept breaker holds its failures'];
        yield 'no trips' => [[], 'a kept breaker holds its failures'];
        yield 'a count below 0' => [
            ['failures' => -1, 'trips' => 0],
            "a kept breaker's failures is a number from 0 to 4294967295, not -1",
        ];
        yield 'a truth' => [
            ['failures' => 0, 'trips' => true],
            "a kept breaker's trips is a number from 0 to 4294967295, not true",
        ];
        yield 'a fraction' => [
            ['failures' => 0, 'trips' => 0, 'open_until_ms' => 1.5],
            "a kept breaker's open_until_ms is a number from 0 to {$most}, not 1.5",
        ];
        yield 'a whole fraction' => [
            ['failures' => 0, 'trips' => 0, 'trial_until_ms' => 2.0],
            "a kept breaker's trial_until_ms is a number from 0 to {$most}, not 2.0",
        ];
        yield 'an instant past the latest' => [
            ['failures' => 0, 'trips' => 0, 'open_until_ms' => $most + 1],
            "a kept breaker's open_until_ms is a number from 0 to {$most}, not " . ($most + 1),
        ];
        yield 'text, which is not quoted' => [
            ['failures' => 0, 'trips' => 0, 'target' => 'a token'],
            "a kept breaker's target is a number from 0 to 4294967295, not text",
        ];
        yield 'an array' => [
            ['failures' => [], 'trips' => 0],
            "a kept breaker's failures is a number from 0 to 4294967295, not an array",
        ];
    }

    #[\PHPUnit\Framework\Attributes\DataProvider('unreadableBreakers')]
    public function testAKeptBreakerThatIsNoneIsRefusedAndSaysWhy(mixed $kept, string $message): void
    {
        try {
            Breaker::fromArray($kept);
            self::fail('it was read');
        } catch (UnreadableBreaker $refused) {
            self::assertSame(UnexpectedValueException::class, get_parent_class($refused));
            self::assertSame($message, $refused->getMessage());
            self::assertSame('unreadable', $refused->kind());
        }
    }

    public function testABucketLetsABurstThroughAndOneMoreEachInterval(): void
    {
        $rate = new Rate(1000, 2);
        self::assertSame([1000, 2], [$rate->every, $rate->burst]);
        self::assertSame(1, new Rate(1000)->burst);
        $clock = self::at(self::AT);
        $first = Bucket::full()->take($rate, $clock);
        self::assertSame([true, 1, 0, 1000], self::taken($first));
        $second = $first->bucket->take($rate, $clock);
        self::assertSame([true, 0, 0, 2000], self::taken($second));
        self::assertSame(self::AT + 2000, $second->bucket->fullAt);
        $refused = $second->bucket->take($rate, $clock);
        self::assertSame([false, 0, 1000, 2000], self::taken($refused));
        self::assertSame($second->bucket->toArray(), $refused->bucket->toArray());
        self::assertSame([false, 0, null, 2000], self::taken($second->bucket->peek($rate, $clock, 3)));
        $peeked = $first->bucket->peek($rate, $clock);
        self::assertSame([true, 0, 0, 2000], self::taken($peeked));
        self::assertSame($first->bucket->toArray(), $peeked->bucket->toArray());
        $clock->advance(1000);
        self::assertTrue($second->bucket->take($rate, Stopped::at('2027-01-15T08:00:01Z'))->admitted);
        self::assertSame(self::AT + 1000, $second->bucket->giveBack($rate, 1)->fullAt);
        self::assertSame(0, $second->bucket->giveBack($rate, 4_294_967_295)->fullAt);
        $unpaced = Rate::unpaced();
        self::assertSame([0, 1], [$unpaced->every, $unpaced->burst]);
        self::assertSame([true, 1, 0, 0], self::taken(Bucket::full()->take($unpaced, null, 9)));
        // PHP's own clock finds a bucket that was emptied in 2020 full.
        $emptied = Bucket::full()->take($rate, Stopped::at('2020-01-01T00:00:00Z'), 2)->bucket;
        self::assertSame([true, 1, 0, 1000], self::taken($emptied->take($rate)));
    }

    public function testATurnIsNeverRefusedAndWaitsUntilTheBucketHoldsIt(): void
    {
        $rate = new Rate(1000, 2);
        $clock = self::at(self::AT);
        $bucket = Bucket::full();
        $waits = [];
        foreach (range(1, 4) as $_) {
            $turn = $bucket->turn($rate, $clock);
            $waits[] = $turn->wait;
            $bucket = $turn->bucket;
        }
        self::assertSame([0, 0, 1000, 2000], $waits);
        self::assertSame(self::AT + 4000, $bucket->fullAt);
        $unpaced = $bucket->turn(Rate::unpaced(), $clock);
        self::assertSame([0, self::AT + 4000], [$unpaced->wait, $unpaced->bucket->fullAt]);
    }

    public function testAKeptBucketIsReadAndWrittenAsEveryLanguageKeepsIt(): void
    {
        $bucket = Bucket::fromArray(['full_at_ms' => Breaker::MOST_INSTANT]);
        self::assertSame(['full_at_ms' => Breaker::MOST_INSTANT], $bucket->toArray());
        self::assertSame(['full_at_ms' => Breaker::MOST_INSTANT], $bucket->jsonSerialize());
        self::assertSame('{"full_at_ms":0}', json_encode(Bucket::full()));
        self::assertSame(Breaker::MOST_INSTANT, $bucket->fullAt);
        $refusals = [
            'a kept bucket is an object' => [1],
            'a kept bucket holds full_at_ms alone' => ['full_at_ms' => 1, 'rate' => 2],
            'a kept bucket holds its full_at_ms' => ['full_at_ms' => null],
            "a kept bucket's full_at_ms is a number from 0 to 9007199254740991, not -1" => ['full_at_ms' => -1],
        ];
        foreach ($refusals as $message => $kept) {
            try {
                Bucket::fromArray($kept);
                self::fail('it was read');
            } catch (UnreadableBucket $refused) {
                self::assertSame(UnexpectedValueException::class, get_parent_class($refused));
                self::assertSame([$message, 'unreadable'], [$refused->getMessage(), $refused->kind()]);
            }
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $classes = [
            Jitter::class,
            Draw::class,
            Target::class,
            Admission::class,
            Outcome::class,
            Breaker::class,
            UnreadableBreaker::class,
            Taken::class,
            Turn::class,
            Bucket::class,
            UnreadableBucket::class,
        ];
        foreach ($classes as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    public function testAValueIsReadOnlyAndHoldsNothingElse(): void
    {
        $values = [
            [Backoff::standard(), 'first'],
            [Trip::standard(), 'failures'],
            [Breaker::closed(), 'failures'],
            [Bucket::full(), 'fullAt'],
            [new Rate(1), 'every'],
            [Target::of('a'), 'hash'],
        ];
        foreach ($values as [$value, $property]) {
            $class = $value::class;
            self::assertSame('No setter available for this property.', self::written($value, $property));
            self::assertSame("Cannot create dynamic property {$class}::\$more", self::written($value, 'more'));
            $serialised = static function () use ($value): void {
                serialize($value);
            };
            self::assertSame("Serialization of '{$class}' is not allowed", self::refusal($serialised));
        }
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        return self::refusal(static function () use ($class): void {
            new $class();
        });
    }

    /** What writing `property` of `value` throws, by its message. */
    private static function written(object $value, string $property): string
    {
        return self::refusal(static function () use ($value, $property): void {
            // @phpstan-ignore property.dynamicName (each value's own property, written on purpose, to be refused)
            $value->{$property} = 1;
        });
    }

    /** What `call` throws, by its message. */
    private static function refusal(Closure $call): string
    {
        try {
            $call();
        } catch (Throwable $refused) {
            return $refused->getMessage();
        }
        self::fail('nothing was refused');
    }

    /**
     * What an outcome holds: its kind, its target's hash and the wait it names.
     *
     * @return array{OutcomeKind, ?int, ?int}
     */
    private static function told(Outcome $outcome): array
    {
        return [$outcome->kind, $outcome->target?->hash, $outcome->after];
    }

    /**
     * What an admission says: its kind, until when, and whether the request goes.
     *
     * @return array{AdmissionKind, ?int, bool}
     */
    private static function asked(Admission $admission): array
    {
        return [$admission->kind, $admission->until, $admission->admitted];
    }

    /**
     * What a breaker holds but its target.
     *
     * @return array{int, int, ?int, ?int}
     */
    private static function kept(Breaker $breaker): array
    {
        return [$breaker->failures, $breaker->trips, $breaker->openUntil, $breaker->trialUntil];
    }

    /**
     * What taking from a bucket came to, but the bucket after it.
     *
     * @return array{bool, int, ?int, int}
     */
    private static function taken(Taken $taken): array
    {
        return [$taken->admitted, $taken->remaining, $taken->wait, $taken->fullIn];
    }

    /** A clock stopped `ms` milliseconds after 1970. */
    private static function at(int $ms): StoppedClock
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $clock->advance($ms);

        return $clock;
    }
}

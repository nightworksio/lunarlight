<?php

declare(strict_types=1);

namespace Lunarlight\Backoff\Tests;

use Lunarlight\Backoff\Admission;
use Lunarlight\Backoff\AdmissionKind;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\OutcomeKind;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use Lunarlight\Backoff\UnreadableBreaker;
use Lunarlight\Tools\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/** What the vectors do not ask: the constants of the crate, a kept breaker refused, and the trial held alone. */
final class BreakerTest extends TestCase
{
    public function testTheConstantsAreTheCrates(): void
    {
        $tables = Tables::of('backoff');
        $standard = Trip::standard();
        self::assertSame($tables['STANDARD_TRIP'], [
            'failures' => $standard->failures,
            'first_ms' => $standard->pause->first,
            'jitter' => $standard->pause->jitter,
            'longest_ms' => $standard->pause->longest,
            'trial_ms' => $standard->trial,
        ]);
        self::assertSame($tables['MOST_INSTANT_MS'], Breaker::MOST_INSTANT);
        $named = static fn(AdmissionKind|OutcomeKind $kind): string => $kind->value;
        self::assertSame($tables['ADMISSION_KINDS'], array_map($named, AdmissionKind::cases()));
        self::assertSame($tables['OUTCOMES'], array_map($named, OutcomeKind::cases()));
    }

    public function testATrialHoldsTheBreakerAloneUntilItIsAnsweredOrItsHoldRunsOut(): void
    {
        $trip = self::trip();
        $breaker = self::opened($trip);
        self::assertSame(
            [2, 1, 10_000, null],
            [$breaker->failures(), $breaker->trips(), $breaker->openUntil(), $breaker->trialUntil()],
        );
        self::assertSame(Target::of('b')->get(), $breaker->target()?->get());
        $open = $breaker->admit($trip, 9_999);
        self::assertSame([AdmissionKind::Open, 10_000, false], [$open->kind, $open->until, $open->admitted()]);
        self::assertSame($breaker, $open->breaker);
        $trial = $breaker->admit($trip, 10_000);
        self::assertSame([AdmissionKind::Trial, 15_000, true], [$trial->kind, $trial->until, $trial->admitted()]);
        $trying = $trial->breaker->admit($trip, 14_999);
        self::assertSame([AdmissionKind::Trying, 15_000], [$trying->kind, $trying->until]);
        $next = $trial->breaker->admit($trip, 15_000);
        self::assertSame([AdmissionKind::Trial, 20_000], [$next->kind, $next->until]);
        // The lost trial's failure, late, is not the trial's.
        $late = $next->breaker->settle($trip, $trial, Outcome::failed(null), 16_000, null);
        self::assertSame($next->breaker, $late);
        self::assertEquals(Breaker::closed(), $late->settle($trip, $next, Outcome::answered(), 16_000, null));
        $none = new Trip(2, $trip->pause, 0);
        self::assertSame(10_001, $breaker->admit($none, 10_000)->until);
    }

    public function testAClosedBreakerCountsFailuresAboutAnotherTargetAndNothingElse(): void
    {
        $trip = self::trip();
        $breaker = Breaker::closed();
        for ($i = 0; $i < 5; $i++) {
            $breaker = self::asked($trip, $breaker, 0, Outcome::failedAbout('a'));
        }
        self::assertSame([1, null], [$breaker->failures(), $breaker->openUntil()]);
        self::assertSame($breaker, self::asked($trip, $breaker, 0, Outcome::untold()));
        $closed = self::asked($trip, $breaker, 0, Outcome::answered());
        self::assertSame(AdmissionKind::Closed, $closed->admit($trip, 0)->kind);
        self::assertNull($closed->admit($trip, 0)->until);
        $once = new Trip(0, $trip->pause, 1);
        self::assertSame(10_000, self::asked($once, Breaker::closed(), 0, Outcome::failed(null))->openUntil());
        $most = new Trip(Backoff::MOST_FAILURES, $trip->pause, 1);
        $counted = self::asked($most, Breaker::closed(), 0, Outcome::failed(null));
        self::assertSame([1, null], [$counted->failures(), $counted->openUntil()], 'the most is a count');
    }

    public function testARateLimitOpensItAtOnceAndALateOneExtendsThePause(): void
    {
        $trip = self::trip();
        self::assertSame(25_000, self::asked($trip, Breaker::closed(), 0, Outcome::throttled(25_000))->openUntil());
        self::assertSame(40_000, self::asked($trip, Breaker::closed(), 0, Outcome::throttled(3_600_000))->openUntil());
        $named = self::asked($trip, Breaker::closed(), 0, Outcome::throttled(null));
        self::assertSame([10_000, 1, 0], [$named->openUntil(), $named->trips(), $named->failures()]);
        $closed = Breaker::closed();
        $early = $closed->admit($trip, 0);
        $breaker = self::opened($trip);
        $trial = $breaker->admit($trip, 10_000);
        $breaker = $trial->breaker->settle($trip, $early, Outcome::throttled(30_000), 10_500, null);
        self::assertSame([40_500, 15_000, 2], [$breaker->openUntil(), $breaker->trialUntil(), $breaker->trips()]);
        $breaker = $breaker->settle($trip, $early, Outcome::throttled(1), 10_600, null);
        self::assertSame(40_500, $breaker->openUntil());
        $failed = $breaker->settle($trip, $trial, Outcome::failed(null), 11_000, null);
        self::assertSame([3, 51_000, null], [$failed->failures(), $failed->openUntil(), $failed->trialUntil()]);
        $handed = $trial->breaker->settle($trip, $trial, Outcome::failedAbout('b'), 11_000, null);
        self::assertSame([null, 1], [$handed->trialUntil(), $handed->trips()]);
        $given = $trial->breaker->settle($trip, $trial, Outcome::untold(), 11_000, null);
        self::assertNull($given->trialUntil());
        $refused = $breaker->admit($trip, 11_000);
        self::assertSame($breaker, $breaker->settle($trip, $refused, Outcome::answered(), 11_000, null));
    }

    public function testEveryInstantIsHeldToTheLatestABreakerHolds(): void
    {
        $most = Breaker::MOST_INSTANT;
        $longest = new Trip(1, new Backoff($most, $most, false), $most);
        $breaker = self::asked($longest, Breaker::closed(), $most + 1, Outcome::failed(null));
        self::assertSame($most, $breaker->openUntil());
        self::assertSame($most, $breaker->admit($longest, $most)->until);
        $kept = Breaker::fromArray(['failures' => 0, 'trips' => 1, 'open_until_ms' => 0]);
        self::assertSame($most, $kept->admit($longest, \PHP_INT_MAX)->until);
        self::assertSame(5_000, $kept->admit(self::trip(), -5)->until);
    }

    public function testABreakerIsKeptAsTheSameJsonInEveryLanguage(): void
    {
        $trip = self::trip();
        $breaker = self::opened($trip)->admit($trip, 10_000)->breaker;
        $kept = [
            'failures' => 2,
            'trips' => 1,
            'open_until_ms' => 10_000,
            'trial_until_ms' => 15_000,
            'target' => Target::of('b')->get(),
        ];
        self::assertSame($kept, $breaker->toArray());
        self::assertSame(json_encode($kept), json_encode($breaker));
        self::assertEquals($breaker, Breaker::fromArray($kept));
        self::assertSame(
            '{"failures":0,"trips":0,"open_until_ms":null,"trial_until_ms":null,"target":null}',
            json_encode(Breaker::closed()),
        );
        self::assertSame(3, Breaker::fromArray(['failures' => 3, 'trips' => 0])->failures());
    }

    /** @return iterable<string, array{mixed, string}> */
    public static function unreadable(): iterable
    {
        yield 'a list' => [[1], 'a kept breaker is an object'];
        yield 'a text' => ['{}', 'a kept breaker is an object'];
        yield 'nothing' => [[], 'a kept breaker holds its failures'];
        yield 'another key' => [['failures' => 0, 'trips' => 0, 'more' => 1], 'a kept breaker holds no more'];
        yield 'a negative count' => [
            ['failures' => -1, 'trips' => 0],
            "a kept breaker's failures is a number from 0 to 4294967295, not -1",
        ];
        yield 'a count past 32 bits' => [['failures' => 0, 'trips' => 0x1_0000_0000], 'not 4294967296'];
        yield 'an instant past the latest' => [
            ['failures' => 0, 'trips' => 0, 'open_until_ms' => Breaker::MOST_INSTANT + 1],
            'not 9007199254740992',
        ];
        yield 'a fraction' => [['failures' => 0, 'trips' => 0, 'trial_until_ms' => 1.0], 'not 1.0'];
        yield 'a negative hash' => [
            ['failures' => 0, 'trips' => 0, 'target' => -1],
            'target is a number from 0 to 4294967295',
        ];
        yield 'a text for a count' => [['failures' => '1', 'trips' => 0], 'not "1"'];
        yield 'a long text, by its first characters' => [
            ['failures' => str_repeat('x', 40), 'trips' => 0],
            'not "' . str_repeat('x', 32) . '"…',
        ];
        yield 'a text as long as is shown' => [
            ['failures' => str_repeat('/', 32), 'trips' => 0],
            'not "' . str_repeat('/', 32) . '"',
        ];
        yield 'a truth for a count' => [['failures' => true, 'trips' => 0], 'not true'];
        yield 'a list for a count' => [['failures' => [1], 'trips' => 0], 'not array'];
    }

    #[DataProvider('unreadable')]
    public function testAKeptBreakerThatIsNoneIsRefused(mixed $kept, string $said): void
    {
        $this->expectException(UnreadableBreaker::class);
        $this->expectExceptionMessage($said);
        Breaker::fromArray($kept);
    }

    public function testAnUnreadableBreakerIsOfOneKind(): void
    {
        self::assertSame('unreadable', new UnreadableBreaker('')->kind());
    }

    public function testATargetIsItsFnv1aHash(): void
    {
        self::assertSame([0x811C_9DC5, 0xE40C_292C, 0xBF9C_F968, 0x1E9D_E8C1], [
            Target::of('')->get(),
            Target::of('a')->get(),
            Target::of('foobar')->get(),
            Target::of('é')->get(),
        ]);
        self::assertSame(7, Target::hashed(7)->get());
        self::assertSame(0, Target::hashed(0)->get(), 'the fewest is a hash');
        self::assertSame(Target::MOST, Target::hashed(Target::MOST)->get());
    }

    public function testAHalfOpenBreakerNeverHoldsTwoTrialsAtOnce(): void
    {
        // Many runs of requests let through and answered in any order, at times that only go
        // forward, some never answered at all: no trial is let through while another's hold has not
        // run out, unless the breaker closed in between.
        mt_srand(0x0B4E_A4E2);
        $trip = self::trip();
        $tried = 0;
        for ($run = 0; $run < 200; $run++) {
            $breaker = Breaker::closed();
            $now = 1_800_000_000_000;
            /** @var list<Admission> $out */
            $out = [];
            /** @var list<Admission> $trials */
            $trials = [];
            for ($step = 0; $step < 200; $step++) {
                $now += mt_rand(0, 7_999);
                if (mt_rand(0, 1) === 0 || $out === []) {
                    $breaker = Breaker::fromArray(json_decode((string) json_encode($breaker), true));
                    $admission = $breaker->admit($trip, $now);
                    $breaker = $admission->breaker;
                    if ($admission->kind === AdmissionKind::Trial) {
                        foreach ($trials as $held) {
                            self::assertLessThanOrEqual($now, $held->until, "two trials at {$now}");
                        }
                        $trials[] = $admission;
                        $tried++;
                    }
                    if ($admission->admitted()) {
                        $out[] = $admission;
                    }

                    continue;
                }
                $index = mt_rand(0, \count($out) - 1);
                $admission = $out[$index];
                array_splice($out, $index, 1);
                $settled = static fn(Admission $trial): bool => $trial !== $admission;
                $trials = array_values(array_filter($trials, $settled));
                $outcome = match (mt_rand(0, 5)) {
                    0 => Outcome::answered(),
                    1 => Outcome::untold(),
                    2 => Outcome::throttled(mt_rand(0, 49_999)),
                    3 => null,
                    default => Outcome::failedAbout(['a', 'b', 'c'][mt_rand(0, 2)]),
                };
                if ($outcome === null) {
                    continue;
                }
                $breaker = $breaker->settle($trip, $admission, $outcome, $now, mt_rand(0, 0xFFFF));
                if ($breaker->openUntil() === null) {
                    $trials = [];
                }
            }
        }
        self::assertGreaterThan(400, $tried);
    }

    /** Two failures, a pause of 10 s doubling to 40 s, not jittered, and a trial held for 5 s. */
    private static function trip(): Trip
    {
        return new Trip(2, new Backoff(10_000, 40_000, false), 5_000);
    }

    /** A breaker that opened at 0 for 10 s, after two failures about `a` and `b`. */
    private static function opened(Trip $trip): Breaker
    {
        $once = self::asked($trip, Breaker::closed(), 0, Outcome::failedAbout('a'));

        return self::asked($trip, $once, 0, Outcome::failedAbout('b'));
    }

    /** `breaker` after a request let through at `now` came to `outcome` at once. */
    private static function asked(Trip $trip, Breaker $breaker, int $now, Outcome $outcome): Breaker
    {
        $admission = $breaker->admit($trip, $now);

        return $admission->breaker->settle($trip, $admission, $outcome, $now, null);
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use Lunarlight\Backoff\Admission;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Bucket;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\Rate;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use Lunarlight\Backoff\UnreadableBreaker;
use Lunarlight\Backoff\UnreadableBucket;
use Lunarlight\Clock\StoppedClock;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\Vector;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/backoff/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is told by its first directory; the shapes are written at the
 * head of `crates/lunarlight-backoff/tests/vectors.rs`. A breaker and a bucket are told each
 * step's time by the extension's own stopped clock.
 */
final class BackoffVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'backoff';

    protected function answer(Input $input): array
    {
        $kind = strstr((string) $this->dataName(), '/', true);

        return match ($kind) {
            'wait' => ['ok' => ['wait_ms' => self::backoff($input, 'first_ms', 'longest_ms')->wait(
                $input->number('failures'),
                self::maybe($input, 'draw'),
            )]],
            'jitter' => self::jitter($input),
            'share' => ['ok' => ['wait_ms' => Draw::share($input->number('whole_ms'), $input->number('draw'))]],
            'breaker' => ['ok' => self::stepped($input)],
            'kept' => self::kept($input),
            'target' => ['ok' => ['hash' => Target::of($input->text('name'))->hash]],
            'bucket' => ['ok' => self::filled($input)],
            'kept-bucket' => self::keptBucket($input),
            default => throw new RuntimeException("no kind of case {$kind}"),
        };
    }

    /** The backoff `input` writes, from its waits under `first` and `longest` and its `jitter`. */
    private static function backoff(Input $input, string $first, string $longest): Backoff
    {
        $jitter = $input->any('jitter');
        \assert(\is_bool($jitter));

        return new Backoff($input->number($first), $input->number($longest), $jitter);
    }

    /**
     * A wait moved by a share of it, or an `out_of_range` for a share above all of it.
     *
     * @return array<string, mixed>
     */
    private static function jitter(Input $input): array
    {
        $jitter = Jitter::percent($input->number('percent'));
        $wait = $input->number('wait_ms');
        $draw = $input->number('draw');

        return $jitter === null
            ? ['error' => 'out_of_range']
            : ['ok' => ['wait_ms' => $jitter->spread($wait, $draw)]];
    }

    /**
     * A breaker taken through its steps, each answered with the breaker after it, and an admission
     * with what it said.
     *
     * @return array<string, mixed>
     */
    private static function stepped(Input $input): array
    {
        $given = $input->object('trip');
        $trip = new Trip(
            $given->number('failures'),
            self::backoff($given, 'first_ms', 'longest_ms'),
            $given->number('trial_ms'),
        );
        $kept = $input->any('breaker');
        $breaker = $kept === null ? Breaker::closed() : Breaker::fromArray(self::decoded($kept));
        /** @var array<int, Admission> $admissions */
        $admissions = [];
        $steps = [];
        foreach ($input->objects('steps') as $at => $step) {
            $clock = self::at($step->number('at_ms'));
            if ($step->text('event') === 'admit') {
                $admitted = $admissions[$at] = $breaker->admit($trip, $clock);
                $breaker = $admitted->breaker;
                $steps[] = [
                    'admission' => ['kind' => $admitted->kind->value, 'until_ms' => $admitted->until],
                    'breaker' => $breaker,
                ];

                continue;
            }
            \assert($step->text('event') === 'settle');
            $admitted = $admissions[$step->number('admission')] ?? throw new RuntimeException('no such admission');
            $breaker = $breaker->settle($trip, $admitted, self::outcome($step), $clock, self::maybe($step, 'draw'));
            $steps[] = ['breaker' => $breaker];
        }

        return ['steps' => $steps];
    }

    /** The outcome a step names. */
    private static function outcome(Input $step): Outcome
    {
        $target = $step->maybe('target');
        $after = self::maybe($step, 'after_ms');

        return match ($step->text('outcome')) {
            'answered' => Outcome::answered(),
            'failed' => $target === null ? Outcome::failed() : Outcome::failedAbout($target),
            'throttled' => Outcome::throttled($after),
            'untold' => Outcome::untold(),
            default => throw new RuntimeException('no such outcome'),
        };
    }

    /**
     * A kept breaker as it is written back, or an `unreadable` where it is none.
     *
     * @return array<string, mixed>
     */
    private static function kept(Input $input): array
    {
        try {
            return ['ok' => ['breaker' => Breaker::fromArray(self::decoded($input->any('kept')))]];
        } catch (UnreadableBreaker $unreadable) {
            return ['error' => $unreadable->kind()];
        }
    }

    /**
     * A bucket taken through its steps, each answered with the bucket after it.
     *
     * @return array<string, mixed>
     */
    private static function filled(Input $input): array
    {
        $given = $input->object('rate');
        $rate = new Rate($given->number('every_ms'), $given->number('burst'));
        $kept = $input->any('bucket');
        $bucket = $kept === null ? Bucket::full() : Bucket::fromArray(self::decoded($kept));
        $steps = [];
        foreach ($input->objects('steps') as $step) {
            $event = $step->text('event');
            if ($event === 'give_back') {
                $bucket = $bucket->giveBack($rate, $step->number('cost'));
                $steps[] = ['bucket' => $bucket];

                continue;
            }
            $clock = self::at($step->number('at_ms'));
            if ($event === 'turn') {
                $turn = $bucket->turn($rate, $clock);
                $bucket = $turn->bucket;
                $steps[] = ['turn' => ['wait_ms' => $turn->wait], 'bucket' => $bucket];

                continue;
            }
            $cost = $step->number('cost');
            $taken = match ($event) {
                'take' => $bucket->take($rate, $clock, $cost),
                'peek' => $bucket->peek($rate, $clock, $cost),
                default => throw new RuntimeException("no event {$event}"),
            };
            $bucket = $taken->bucket;
            $steps[] = [
                'taken' => [
                    'admitted' => $taken->admitted,
                    'remaining' => $taken->remaining,
                    'wait_ms' => $taken->wait,
                    'full_in_ms' => $taken->fullIn,
                ],
                'bucket' => $bucket,
            ];
        }

        return ['steps' => $steps];
    }

    /**
     * A kept bucket as it is written back, or an `unreadable` where it is none.
     *
     * @return array<string, mixed>
     */
    private static function keptBucket(Input $input): array
    {
        try {
            return ['ok' => ['bucket' => Bucket::fromArray(self::decoded($input->any('kept')))]];
        } catch (UnreadableBucket $unreadable) {
            return ['error' => $unreadable->kind()];
        }
    }

    /** The number `name` holds, or null where it is null or left out. */
    private static function maybe(Input $input, string $name): ?int
    {
        return $input->has($name) && $input->any($name) !== null ? $input->number($name) : null;
    }

    /** `value` as a store hands it over: its JSON, decoded into arrays. */
    private static function decoded(mixed $value): mixed
    {
        return json_decode(Vector::json($value), true, flags: JSON_THROW_ON_ERROR);
    }

    /** A clock stopped `ms` milliseconds after 1970. */
    private static function at(int $ms): StoppedClock
    {
        $clock = new StoppedClock(new DateTimeImmutable('@0'));
        $clock->advance($ms);

        return $clock;
    }
}

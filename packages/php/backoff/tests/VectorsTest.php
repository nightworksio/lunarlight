<?php

declare(strict_types=1);

namespace Lunarlight\Backoff\Tests;

use Lunarlight\Backoff\Admission;
use Lunarlight\Backoff\Backoff;
use Lunarlight\Backoff\Breaker;
use Lunarlight\Backoff\Draw;
use Lunarlight\Backoff\Jitter;
use Lunarlight\Backoff\Outcome;
use Lunarlight\Backoff\Target;
use Lunarlight\Backoff\Trip;
use Lunarlight\Backoff\UnreadableBreaker;
use Lunarlight\Tools\Input;
use Lunarlight\Tools\VectorsTestCase;
use RuntimeException;

/**
 * Every vector of `vectors/backoff/`, whose shapes are written at the head of
 * `crates/lunarlight-backoff/tests/vectors.rs`. A case's kind is told by its first directory.
 */
final class VectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'backoff';

    protected function answer(Input $input): array
    {
        return match ($this->kind()) {
            'wait' => self::waited($input),
            'jitter' => self::moved($input),
            'share' => ['ok' => ['wait_ms' => Draw::share($input->number('whole_ms'), $input->number('draw'))]],
            'breaker' => self::stepped($input),
            'kept' => self::kept($input),
            'target' => ['ok' => ['hash' => Target::of($input->text('name'))->get()]],
            default => throw new RuntimeException("no kind of case {$this->kind()}"),
        };
    }

    /** @return array<string, mixed> */
    private static function waited(Input $input): array
    {
        $backoff = new Backoff(
            $input->number('first_ms'),
            $input->number('longest_ms'),
            $input->any('jitter') === true,
        );
        $draw = $input->any('draw');
        $failures = $input->number('failures');

        return ['ok' => ['wait_ms' => $backoff->wait($failures, \is_int($draw) ? $draw : null)]];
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
            new Backoff($given->number('first_ms'), $given->number('longest_ms'), $given->any('jitter') === true),
            $given->number('trial_ms'),
        );
        $kept = $input->any('breaker');
        $breaker = $kept === null ? Breaker::closed() : Breaker::fromArray(self::decoded($kept));
        /** @var array<int, Admission> $admissions */
        $admissions = [];
        $answers = [];
        foreach ($input->objects('steps') as $number => $step) {
            $at = $step->number('at_ms');
            if ($step->text('event') === 'admit') {
                $admission = $admissions[$number] = $breaker->admit($trip, $at);
                $breaker = $admission->breaker;
                $answers[] = [
                    'admission' => ['kind' => $admission->kind->value, 'until_ms' => $admission->until],
                    'breaker' => $breaker->toArray(),
                ];

                continue;
            }
            $admission = $admissions[$step->number('admission')] ?? throw new RuntimeException('no such admission');
            $target = $step->maybe('target');
            $after = $step->any('after_ms');
            $outcome = match ($step->text('outcome')) {
                'answered' => Outcome::answered(),
                'failed' => Outcome::failed($target === null ? null : Target::of($target)),
                'throttled' => Outcome::throttled(\is_int($after) ? $after : null),
                'untold' => Outcome::untold(),
                default => throw new RuntimeException('no such outcome'),
            };
            $draw = $step->any('draw');
            $breaker = $breaker->settle($trip, $admission, $outcome, $at, \is_int($draw) ? $draw : null);
            $answers[] = ['breaker' => $breaker->toArray()];
        }

        return ['ok' => ['steps' => $answers]];
    }

    /** @return array<string, mixed> */
    private static function kept(Input $input): array
    {
        try {
            return ['ok' => ['breaker' => Breaker::fromArray(self::decoded($input->any('kept')))->toArray()]];
        } catch (UnreadableBreaker $unreadable) {
            return ['error' => $unreadable->kind()];
        }
    }

    /** `value` as `json_decode` reads JSON into arrays, as a store's JSON is read. */
    private static function decoded(mixed $value): mixed
    {
        return json_decode(json_encode($value, JSON_THROW_ON_ERROR), true, flags: JSON_THROW_ON_ERROR);
    }

    /** @return array<string, mixed> */
    private static function moved(Input $input): array
    {
        $jitter = Jitter::percent($input->number('percent'));
        $wait = $input->number('wait_ms');
        $draw = $input->number('draw');

        return $jitter === null ? ['error' => 'out_of_range'] : ['ok' => ['wait_ms' => $jitter->spread($wait, $draw)]];
    }
}

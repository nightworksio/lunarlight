<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;
use Lunarlight\Schedule\Cron;
use Lunarlight\Schedule\Field;
use Lunarlight\Schedule\Gap;
use Lunarlight\Schedule\Interval;
use Lunarlight\Schedule\Quiet;
use Lunarlight\Schedule\Schedule;
use Lunarlight\Schedule\ScheduleError;
use Lunarlight\Schedule\Wall;
use Lunarlight\Schedule\Weekly;
use Lunarlight\Tests\Support\Input;
use Lunarlight\Tests\Support\VectorsTestCase;
use RuntimeException;

/**
 * Every vector under `vectors/schedule/`, answered by the extension's classes as the crate's own
 * runner answers it. A case's kind is the directory its path begins with: `cron/` reads an
 * expression into its fields, `fires/` the instants a schedule fires at, `interval/` those that
 * come every so many minutes, `quiet/` and `weekly/`
 * the stretch of a window each instant is in or comes before, and `instant/` the instant a wall
 * clock stands for in a zone; the shapes are written at the head of
 * `crates/lunarlight-schedule/tests/vectors.rs`. A refusal about a field names it beside its kind.
 */
final class ScheduleVectorsTest extends VectorsTestCase
{
    protected const string COMPONENT = 'schedule';

    protected function answer(Input $input): array
    {
        $case = (string) $this->dataName();
        try {
            return ['ok' => match (true) {
                str_starts_with($case, 'cron/') => self::read($input),
                str_starts_with($case, 'fires/') => self::fired($input),
                str_starts_with($case, 'interval/') => self::every($input),
                str_starts_with($case, 'quiet/') => self::quiet($input),
                str_starts_with($case, 'weekly/') => self::weekly($input),
                str_starts_with($case, 'instant/') => self::placed($input),
                default => throw new RuntimeException("no kind of case {$case}"),
            }];
        } catch (ScheduleError $error) {
            $field = $error->field;

            return $field === null
                ? ['error' => $error->kind()]
                : ['error' => $error->kind(), 'field' => $field->value];
        }
    }

    /**
     * An expression's fields, each as its values.
     *
     * @return array<string, list<int>|bool>
     */
    private static function read(Input $input): array
    {
        $cron = Cron::parse($input->text('text'));
        $fields = [];
        foreach (Field::cases() as $field) {
            $fields[$field->value] = $cron->values($field);
        }

        return [...$fields, 'either_day' => $cron->eitherDay()];
    }

    /**
     * The instants a schedule fires at.
     *
     * @return list<string>
     */
    private static function fired(Input $input): array
    {
        $after = new DateTimeImmutable($input->text('after'));
        $count = $input->number('count');

        return self::first(new Schedule(Cron::parse($input->text('cron')), $input->text('zone')), $after, $count);
    }

    /**
     * The instants of an interval. After which, and how many, is read first, as an interval that is
     * refused has none.
     *
     * @return list<string>
     */
    private static function every(Input $input): array
    {
        $after = new DateTimeImmutable($input->text('after'));
        $count = $input->number('count');

        return self::first(new Interval($input->number('minutes')), $after, $count);
    }

    /**
     * The first `$count` instants `$firing` names after `$after`.
     *
     * @return list<string>
     */
    private static function first(Interval|Schedule $firing, DateTimeImmutable $after, int $count): array
    {
        $times = [];
        foreach ($firing->fires($after) as $at) {
            if (\count($times) === $count) {
                break;
            }
            $times[] = self::written($at);
        }

        return $times;
    }

    /**
     * Whether a window holds each instant, and the stretch it is in or comes before. The instants
     * are read first, as a window that is refused answers for none of them.
     *
     * @return list<array{holds: bool, start: string, end: string}>
     */
    private static function quiet(Input $input): array
    {
        $at = $input->texts('at');

        return self::stretches(Quiet::parse($input->text('window'), $input->text('zone')), $at);
    }

    /**
     * A weekly window as it is written back, and its answer for each instant as a quiet one's.
     *
     * @return array{written: string, stretches: list<array{holds: bool, start: string, end: string}>}
     */
    private static function weekly(Input $input): array
    {
        $at = $input->texts('at');
        $window = Weekly::parse($input->text('window'), $input->text('zone'));

        return ['written' => (string) $window, 'stretches' => self::stretches($window, $at)];
    }

    /**
     * For each instant of `at`, whether `window` holds it, and the stretch it is in or comes before.
     *
     * @param list<string> $at
     * @return list<array{holds: bool, start: string, end: string}>
     */
    private static function stretches(Quiet|Weekly $window, array $at): array
    {
        return array_map(static function (string $moment) use ($window): array {
            $at = new DateTimeImmutable($moment);
            $stretch = $window->stretch($at) ?? throw new RuntimeException("{$moment} has no stretch");
            if ($stretch->holds($at) !== $window->holds($at)) {
                throw new RuntimeException("{$moment} is held by its stretch and not by its window, or the reverse");
            }

            return [
                'holds' => $stretch->holds($at),
                'start' => self::written($stretch->start),
                'end' => self::written($stretch->end),
            ];
        }, $at);
    }

    /** The instant a wall clock stands for in a zone, or nothing past what the engine holds. */
    private static function placed(Input $input): ?string
    {
        $wall = $input->text('wall');
        if (preg_match('/^(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)$/', $wall, $part) !== 1) {
            throw new RuntimeException("{$wall} is no wall clock");
        }
        [, $year, $month, $day, $hour, $minute, $second] = array_map(intval(...), $part);
        $at = Schedule::instant(
            $input->text('zone'),
            new Wall($year, $month, $day, $hour, $minute, $second),
            Gap::from($input->text('gap')),
        );

        return $at === null ? null : self::written($at);
    }

    /**
     * `at` as the vectors write a time: RFC 3339 in UTC, to the second, a year outside 0 to 9999
     * with its sign and six digits, as ISO 8601 extends it.
     */
    private static function written(DateTimeInterface $at): string
    {
        $utc = DateTimeImmutable::createFromInterface($at)->setTimezone(new DateTimeZone('UTC'));
        $year = (int) $utc->format('Y');
        $written = $year >= 0 && $year <= 9999
            ? \sprintf('%04d', $year)
            : ($year < 0 ? '-' : '+') . \sprintf('%06d', abs($year));

        return $written . $utc->format('-m-d\TH:i:s\Z');
    }
}

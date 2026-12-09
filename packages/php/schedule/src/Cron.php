<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use Lunarlight\Schedule\Internal\Calendar;
use Lunarlight\Schedule\Internal\Wall;
use SensitiveParameter;

/**
 * A five-field cron expression, or one of the four shortcuts that stand for one, and the
 * wall-clock minutes it names, as the Rust crate `lunarlight-schedule` reads it.
 *
 * Each field takes numbers, `*`, ranges `a-b`, steps `/n` after `*`, a range or a number, and
 * lists joined by `,`; Sunday is both `0` and `7`. Where both the day of the month and the day of
 * the week are narrowed, either is enough, and a field that starts with `*` is not narrowed, as
 * Vixie cron reads it. Anything a dialect adds on top is refused with its reason, because two
 * readers of one text that disagree fire a job on different days.
 */
final readonly class Cron
{
    /** The most bytes an expression may have. */
    public const int MOST_BYTES = 1024;

    /** The shortcuts an expression may be, each with the expression it stands for. */
    public const array SHORTCUTS = [
        '@hourly' => '0 * * * *',
        '@daily' => '0 0 * * *',
        '@weekly' => '0 0 * * 0',
        '@monthly' => '0 0 1 * *',
    ];

    /** How many years ahead a next minute is looked for: the calendar repeats every 400. */
    private const int HORIZON_YEARS = 400;

    /** @param array<string, array<int, true>> $fields each field's values, by the field's name */
    private function __construct(#[SensitiveParameter] private array $fields, private bool $eitherDay) {}

    /**
     * The schedule `text` names: five fields, or one of {@see self::SHORTCUTS}, with spaces and
     * tabs around and between them.
     *
     * @throws ScheduleError why it is no schedule
     */
    public static function parse(#[SensitiveParameter] string $text): self
    {
        if (\strlen($text) > self::MOST_BYTES) {
            throw new ScheduleError(Reason::TooLong);
        }
        $text = trim($text, " \t");
        if (str_starts_with($text, '@')) {
            $text = self::SHORTCUTS[$text] ?? throw new ScheduleError(Reason::Shortcut);
        }
        $words = $text === '' ? [] : preg_split('/[ \t]+/', $text);
        if (!\is_array($words) || \count($words) !== 5) {
            throw new ScheduleError(Reason::Fields);
        }
        $fields = [];
        foreach (Field::cases() as $at => $field) {
            $fields[$field->value] = self::fieldValues($words[$at], $field);
        }
        if (isset($fields['weekday'][7])) {
            unset($fields['weekday'][7]);
            $fields['weekday'][0] = true;
        }
        $cron = new self($fields, !str_starts_with($words[2], '*') && !str_starts_with($words[4], '*'));
        if ($cron->never()) {
            throw new ScheduleError(Reason::Never);
        }

        return $cron;
    }

    /** @return list<int> the values `field` holds, from the least, Sunday as 0 */
    public function values(Field $field): array
    {
        $values = array_keys($this->fields[$field->value] ?? []);
        sort($values);

        return $values;
    }

    /** Whether a day either day field names is enough, which is so where both are narrowed. */
    public function eitherDay(): bool
    {
        return $this->eitherDay;
    }

    /** Whether it fires in the minute of `year`-`month`-`day` `hour`:`minute` on a wall clock. */
    public function names(int $year, int $month, int $day, int $hour, int $minute): bool
    {
        return $this->has(Field::Minute, $minute)
            && $this->has(Field::Hour, $hour)
            && $this->dated($year, $month, $day);
    }

    /**
     * The first minute it fires in, on a wall clock, from `from` on, or nothing before the end of
     * the year 9999.
     *
     * @internal
     */
    public function nextWall(Wall $from): ?Wall
    {
        $last = min($from->year + self::HORIZON_YEARS, Wall::LAST_YEAR);
        [$year, $month, $day, $hour, $minute] = [$from->year, $from->month, $from->day, $from->hour, $from->minute];
        while ($year <= $last) {
            if (!$this->has(Field::Month, $month)) {
                [$year, $month, $day, $hour, $minute] = [$month === 12 ? $year + 1 : $year, $month % 12 + 1, 1, 0, 0];
                continue;
            }
            $time = $this->dated($year, $month, $day) ? $this->timeFrom($hour, $minute) : null;
            if ($time !== null) {
                return new Wall($year, $month, $day, $time[0], $time[1]);
            }
            [$hour, $minute] = [0, 0];
            if (++$day > Calendar::daysIn($year, $month)) {
                [$year, $month, $day] = [$month === 12 ? $year + 1 : $year, $month % 12 + 1, 1];
            }
        }

        return null;
    }

    private function has(Field $field, int $value): bool
    {
        return isset($this->fields[$field->value][$value]);
    }

    private function dated(int $year, int $month, int $day): bool
    {
        $byDay = $this->has(Field::Day, $day);
        $byWeekday = $this->has(Field::Weekday, Calendar::weekday($year, $month, $day));

        return ($this->eitherDay ? $byDay || $byWeekday : $byDay && $byWeekday) && $this->has(Field::Month, $month);
    }

    /** @return ?array{int, int} the first hour and minute it fires in from `hour`:`minute` on */
    private function timeFrom(int $hour, int $minute): ?array
    {
        $first = $this->first(Field::Hour, $hour);
        if ($first === $hour) {
            $sameHour = $this->first(Field::Minute, $minute);
            if ($sameHour !== null) {
                return [$hour, $sameHour];
            }
            $first = $this->first(Field::Hour, $hour + 1);
        }

        return $first === null ? null : [$first, (int) $this->first(Field::Minute, 0)];
    }

    /** The least value of `field` from `from` on. */
    private function first(Field $field, int $from): ?int
    {
        for ($value = $from; $value <= 59; ++$value) {
            if ($this->has($field, $value)) {
                return $value;
            }
        }

        return null;
    }

    /**
     * Whether it names only days its months never have. Where either day is enough a weekday falls
     * in every month; otherwise the day of the month has to exist in one of its months.
     */
    private function never(): bool
    {
        if ($this->eitherDay) {
            return false;
        }
        foreach ($this->values(Field::Month) as $month) {
            $longest = match ($month) {
                2 => 29,
                4, 6, 9, 11 => 30,
                default => 31,
            };
            foreach ($this->values(Field::Day) as $day) {
                if ($day <= $longest) {
                    return false;
                }
            }
        }

        return true;
    }

    /** @return array<int, true> the values one comma-separated field names */
    private static function fieldValues(#[SensitiveParameter] string $word, Field $field): array
    {
        $held = [];
        foreach (explode(',', $word) as $part) {
            $held += self::partValues($part, $field);
        }

        return $held;
    }

    /** @return array<int, true> the values one part of a field names */
    private static function partValues(#[SensitiveParameter] string $part, Field $field): array
    {
        self::refuseWords($part, $field);
        [$low, $high] = [$field->low(), $field->high()];
        $step = null;
        $range = $part;
        $slash = strpos($part, '/');
        if ($slash !== false) {
            $range = substr($part, 0, $slash);
            $step = self::number(substr($part, $slash + 1), $field);
            if ($step === 0 || $step > $high) {
                throw new ScheduleError(Reason::Step, $field);
            }
        }
        $dash = strpos($range, '-');
        if ($range === '*') {
            [$first, $last] = [$low, $high];
        } elseif ($dash !== false) {
            [$first, $last] = [
                self::number(substr($range, 0, $dash), $field),
                self::number(substr($range, $dash + 1), $field),
            ];
        } else {
            $first = self::number($range, $field);
            $last = $step === null ? $first : $high;
        }
        if ($first < $low || $first > $high || $last < $low || $last > $high) {
            throw new ScheduleError(Reason::OutOfBounds, $field);
        }
        if ($first > $last) {
            throw new ScheduleError(Reason::Backwards, $field);
        }

        return array_fill_keys(range($first, $last, $step ?? 1), true);
    }

    /** Refuses `L`, `W`, `LW`, `#` and `?` as another dialect's, and any other word as a name. */
    private static function refuseWords(#[SensitiveParameter] string $part, Field $field): void
    {
        if (strpbrk($part, '#?') !== false) {
            throw new ScheduleError(Reason::Special, $field);
        }
        if (preg_match('/[A-Za-z]+/', $part, $word) === 1) {
            $special = \in_array(strtolower($word[0]), ['l', 'w', 'lw'], true);
            throw new ScheduleError($special ? Reason::Special : Reason::Name, $field);
        }
    }

    /** The number `digits` writes, ASCII digits alone; one too large for any field reads as past all. */
    private static function number(#[SensitiveParameter] string $digits, Field $field): int
    {
        if (preg_match('/^[0-9]+$/D', $digits) !== 1) {
            throw new ScheduleError(Reason::Value, $field);
        }
        $digits = ltrim($digits, '0');

        return \strlen($digits) > 9 ? PHP_INT_MAX : (int) $digits;
    }
}

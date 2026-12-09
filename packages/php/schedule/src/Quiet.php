<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Clock\Clock;
use Lunarlight\Schedule\Internal\Wall;
use Lunarlight\Schedule\Internal\Zone;
use SensitiveParameter;
use Stringable;

/**
 * A window someone asked not to be disturbed in: from one time of day to another, every day, read
 * in their zone, as the Rust crate reads it.
 *
 * A window whose end is before its start crosses midnight: `22:00-07:00` is late evening and
 * early morning, one stretch and not two. What it decides is narrow: whether an instant is inside
 * the window, and when that stretch of it ends. Whether something is urgent enough to go anyway
 * is the caller's answer, so a quiet hour never swallows an emergency.
 */
final readonly class Quiet implements Stringable
{
    /** The minutes in a day. */
    private const int DAY = 1440;

    /** How many days on from the day an instant falls on a stretch is looked for. */
    private const int DAYS_AHEAD = 3;

    private function __construct(
        /** When it starts, in minutes from midnight. */
        public int $from,
        /** When it ends, in minutes from midnight. */
        public int $to,
        /** The zone the two times of day are read in. */
        public DateTimeZone $zone,
    ) {}

    /**
     * The window `text` describes, as `HH:MM-HH:MM`, read in `zone`. An hour may be one digit; a
     * minute is two. Spaces and tabs around each time are let be. A window that cannot be read is
     * no window rather than a guess, because guessing here means silence in the wrong hours.
     *
     * @throws ScheduleError why it is no window
     */
    public static function parse(#[SensitiveParameter] string $text, DateTimeZone $zone): self
    {
        if (\strlen($text) > Cron::MOST_BYTES) {
            throw new ScheduleError(Reason::TooLong);
        }
        $dash = strpos($text, '-');
        if ($dash === false) {
            throw new ScheduleError(Reason::Window);
        }
        $from = self::minuteOfDay(substr($text, 0, $dash));
        $to = self::minuteOfDay(substr($text, $dash + 1));
        if ($from === $to) {
            throw new ScheduleError(Reason::NoWidth);
        }

        return new self($from, $to, $zone);
    }

    /**
     * The first stretch of the window that ends after `after`: the one `after` is inside, or else
     * the next. Nothing where there is none before the end of the year 9999.
     *
     * A time of day the clocks skip happens at the instant they jump, and one they repeat the first
     * time it is reached, so a stretch is one unbroken stretch of time even on the nights the
     * clocks change; a stretch wholly inside a skipped stretch of the clock is empty, and is
     * passed over.
     */
    public function stretch(DateTimeImmutable $after): ?Stretch
    {
        $seconds = $after->getTimestamp();
        $today = Wall::of($this->zone, $after)->at(0);
        // The window is as long on the wall clock every day: from its start to its end, past
        // midnight where the end is before the start.
        $length = ($this->to + self::DAY - $this->from) % self::DAY;
        for ($days = -1; $days <= self::DAYS_AHEAD; ++$days) {
            $day = $today->plusDays($days);
            $begins = $day === null ? null : $day->at($this->from);
            $ends = $begins === null ? null : Wall::fromSeconds($begins->seconds() + $length * 60);
            $start = $begins === null ? null : Zone::instant($this->zone, $begins);
            $finish = $ends === null ? null : Zone::instant($this->zone, $ends);
            if ($start !== null && $finish !== null && $finish > $seconds && $start < $finish) {
                return new Stretch(new DateTimeImmutable("@{$start}"), new DateTimeImmutable("@{$finish}"));
            }
        }

        return null;
    }

    /** Whether `at` is inside the window. */
    public function holds(DateTimeImmutable $at): bool
    {
        return $this->stretch($at)?->holds($at) ?? false;
    }

    /** Whether `clock`'s now is inside the window. */
    public function holdsNow(Clock $clock): bool
    {
        return $this->holds($clock->now());
    }

    /** Where `at` is inside the window, when that stretch of it ends: the instant something held back may go. */
    public function ends(DateTimeImmutable $at): ?DateTimeImmutable
    {
        $stretch = $this->stretch($at);

        return $stretch !== null && $stretch->holds($at) ? $stretch->end : null;
    }

    /** The window as it is read, `HH:MM-HH:MM`. */
    public function __toString(): string
    {
        return \sprintf(
            '%02d:%02d-%02d:%02d',
            intdiv($this->from, 60),
            $this->from % 60,
            intdiv($this->to, 60),
            $this->to % 60,
        );
    }

    /** The minute of the day `text` names, as `H:MM` or `HH:MM` with spaces and tabs around it. */
    private static function minuteOfDay(#[SensitiveParameter] string $text): int
    {
        if (preg_match('/^[ \t]*([0-9]{1,2}):([0-9]{2})[ \t]*$/D', $text, $time) !== 1) {
            throw new ScheduleError(Reason::Window);
        }
        [$hour, $minute] = [(int) $time[1], (int) $time[2]];
        if ($hour > 23 || $minute > 59) {
            throw new ScheduleError(Reason::Time);
        }

        return $hour * 60 + $minute;
    }
}

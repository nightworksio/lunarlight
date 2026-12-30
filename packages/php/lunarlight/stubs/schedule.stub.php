<?php

// The classes ext-lunarlight registers for `schedule`, as PHP declares them, for an analysis and
// for an editor, under `Lunarlight\Schedule\`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Schedule {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Iterator;
    use Lunarlight\Clock\Clock;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use Psr\Clock\ClockInterface;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /** A field of a cron expression, by where it stands, under the name it has in every language. */
    enum Field: string
    {
        /** The first field: the minute, 0 to 59. */
        case Minute = 'minute';

        /** The second field: the hour, 0 to 23. */
        case Hour = 'hour';

        /** The third field: the day of the month, 1 to 31. */
        case Day = 'day';

        /** The fourth field: the month, 1 to 12. */
        case Month = 'month';

        /** The fifth field: the day of the week, 0 to 7, Sunday both first and last. */
        case Weekday = 'weekday';
    }

    /** Why a text is not a schedule or a quiet window, by the name each has in every language. */
    enum Reason: string
    {
        /** The text is longer than 1024 bytes, which no schedule needs. */
        case TooLong = 'too_long';

        /** The expression does not have five fields. */
        case Fields = 'fields';

        /** The text starts with `@` and is none of the shortcuts. */
        case Shortcut = 'shortcut';

        /** A field names a month or a day by a word: only numbers are read. */
        case Name = 'name';

        /** A field holds `L`, `W`, `#` or `?`, which other dialects of cron read and this one does not. */
        case Special = 'special';

        /** A part of a field is no number, range or step. */
        case Value = 'value';

        /** A number is outside its field's bounds. */
        case OutOfBounds = 'out_of_bounds';

        /** A range starts after it ends. */
        case Backwards = 'backwards';

        /** A step is zero, or larger than the field's most value, or follows a single number. */
        case Step = 'step';

        /** The expression names only days its months never have. */
        case Never = 'never';

        /** A quiet window is not two times of day joined by `-`. */
        case Window = 'window';

        /** A time of day has an hour past 23 or a minute past 59. */
        case Time = 'time';

        /** A quiet window starts and ends at the same minute. */
        case NoWidth = 'no_width';

        /** A weekly window's days are not names of days joined by `,` and `-`, or a part is kept on no day. */
        case Days = 'days';

        /** A weekly window holds every minute of the week. */
        case Always = 'always';

        /** An interval is of no minute, or of more than those of 365 days. */
        case Interval = 'interval';
    }

    /** What a wall-clock time the clocks skip stands for. */
    enum Gap: string
    {
        /**
         * The instant the clocks jump over it, once however many skipped times are asked for: every
         * schedule and window reads its times so.
         */
        case Jump = 'jump';

        /**
         * The time read with the offset from before the gap, so it moves on by the gap's length, as
         * RFC 5545 places a calendar's times.
         */
        case Shift = 'shift';
    }

    /**
     * Why a text is not a schedule or a quiet window: the reason and the field it is about. It holds
     * nothing of the text. Only the extension makes one. Where the extension carries `problem`, it
     * explains itself as the problem its reader sees.
     */
    final class ScheduleError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /** The field of the expression it is about, where it is about one. */
        public readonly ?Field $field;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with its message as the detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * A time on a wall clock, to the second, with no zone: a date and a time of day as a clock on a
     * wall shows them, which a zone places at an instant, or at none, or at two.
     */
    final class Wall
    {
        /** The year, from -9999 to 9999. */
        public readonly int $year;

        /** The month, from 1. */
        public readonly int $month;

        /** The day of the month, from 1. */
        public readonly int $day;

        /** The hour, from 0 to 23. */
        public readonly int $hour;

        /** The minute, from 0 to 59. */
        public readonly int $minute;

        /** The second, from 0 to 59. */
        public readonly int $second;

        /**
         * The time `year`-`month`-`day` `hour`:`minute`:`second`.
         *
         * @throws ValueError where it is no time the calendar has from the year -9999 to 9999
         */
        public function __construct(int $year, int $month, int $day, int $hour, int $minute, int $second = 0)
        {
        }
    }

    /**
     * A schedule, as the minutes, hours, days of the month, months and days of the week it fires in,
     * read as the crate reads it. Each field takes numbers, `*`, ranges `a-b`, steps `/n` after `*` or
     * a range, and lists joined by `,`; Sunday is both `0` and `7`. Where both the day of the month
     * and the day of the week are narrowed, either is enough, and a field that starts with `*` is not
     * narrowed, as Vixie cron reads it. A step after a single number is refused. Only
     * {@see Cron::parse()} makes one.
     */
    final class Cron
    {
        /** The most bytes an expression may have, as UTF-8. */
        public const int MOST_BYTES = 1024;

        private function __construct()
        {
        }

        /**
         * The schedule `text` names: five fields, or one of {@see Cron::shortcuts()}, with spaces and
         * tabs around and between them.
         *
         * @throws ScheduleError why it is no schedule
         */
        public static function parse(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The shortcuts an expression may be, each with the expression it stands for.
         *
         * @return array<string, string>
         */
        public static function shortcuts(): array
        {
        }

        /**
         * The values `field` holds, from the least, Sunday as 0.
         *
         * @return list<int>
         */
        public function values(Field $field): array
        {
        }

        /** Whether a day either day field names is enough, which is so where both are narrowed. */
        public function eitherDay(): bool
        {
        }

        /** Whether it fires in the minute `wall` falls in. */
        public function names(Wall $wall): bool
        {
        }
    }

    /**
     * A {@see Cron} read in a zone, by its name in the time zone database: the instants it fires at.
     * A minute the clocks skip fires at the instant they jump, once however many such minutes the
     * expression names, and a minute they repeat fires the first time it is reached.
     */
    final class Schedule
    {
        /** When it fires, on a wall clock. */
        public readonly Cron $cron;

        /** The zone it is read in, as it was named. */
        public readonly string $zone;

        /**
         * `cron` read on `zone`'s wall clock.
         *
         * @throws ValueError where the time zone database names no such zone
         */
        public function __construct(Cron $cron, string $zone)
        {
        }

        /**
         * The first instant it fires at after `after`, or none before the end of the year 9999.
         *
         * @throws TypeError where `after` is outside the years the engine reads
         */
        public function nextAfter(DateTimeInterface $after): ?DateTimeImmutable
        {
        }

        /**
         * The first instant it fires at after `clock`'s now, or PHP's own where none is given.
         *
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine reads
         */
        public function next(Clock|ClockInterface|null $clock = null): ?DateTimeImmutable
        {
        }

        /**
         * Every instant it fires at after `after`, in order, each as it is reached. It ends only at the
         * end of the year 9999, so a caller bounds it.
         *
         * @throws TypeError as {@see Schedule::nextAfter()} throws
         */
        public function fires(DateTimeInterface $after): Fires
        {
        }

        /**
         * The instant `wall` stands for in `zone`, a time the clocks skip read as `gap` says, and one
         * they repeat the first time it is reached; or none where it is past the instants the engine
         * holds.
         *
         * @throws ValueError where the time zone database names no such zone
         */
        public static function instant(string $zone, Wall $wall, Gap $gap): ?DateTimeImmutable
        {
        }

        /**
         * The second `at` falls in on `zone`'s wall clock.
         *
         * @throws ValueError where the time zone database names no such zone
         * @throws TypeError where `at` is outside the years the engine reads
         */
        public static function wallOf(string $zone, DateTimeInterface $at): Wall
        {
        }
    }

    /**
     * An instant every so many minutes: each that is a whole number of them after 1 January 1970 at
     * midnight in UTC, so that every process names the same ones. It is for what a cron expression
     * cannot say, whose steps start over each hour, and it reads no wall clock.
     */
    final class Interval
    {
        /** The most minutes between two instants: those of 365 days. */
        public const int MOST_MINUTES = 525600;

        /** How many minutes are between two instants. */
        public readonly int $minutes;

        /**
         * An instant every `minutes` minutes.
         *
         * @throws ScheduleError {@see Reason::Interval} where that is less than one, or more than
         *                       {@see Interval::MOST_MINUTES}
         */
        public function __construct(int $minutes)
        {
        }

        /**
         * The first instant after `after`, or none past the last the engine holds, in the year 9999.
         *
         * @throws TypeError where `after` is outside the years the engine reads
         */
        public function nextAfter(DateTimeInterface $after): ?DateTimeImmutable
        {
        }

        /**
         * The first instant after `clock`'s now, or PHP's own where none is given.
         *
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine reads
         */
        public function next(Clock|ClockInterface|null $clock = null): ?DateTimeImmutable
        {
        }

        /**
         * Every instant after `after`, in order, each as it is reached. It ends only in the year 9999,
         * so a caller bounds it.
         *
         * @throws TypeError as {@see Interval::nextAfter()} throws
         */
        public function fires(DateTimeInterface $after): Fires
        {
        }
    }

    /**
     * The instants a {@see Schedule} or an {@see Interval} fires at after one, in order, each found as
     * `foreach` reaches it, and found again from the first where it starts over. Only their `fires()`
     * makes one.
     *
     * @implements Iterator<int, DateTimeImmutable>
     */
    final class Fires implements Iterator
    {
        private function __construct()
        {
        }

        /** The instant it is at, or `null` past the last. */
        public function current(): ?DateTimeImmutable
        {
        }

        /** How many instants came before the one it is at, from 0. */
        public function key(): int
        {
        }

        /** On to the next instant. */
        public function next(): void
        {
        }

        /** Back to the first instant. */
        public function rewind(): void
        {
        }

        /** Whether it is at an instant, and not past the last. */
        public function valid(): bool
        {
        }
    }

    /** One stretch of a window, as instants: from its start, which it holds, to its end, which it does not. */
    final class Stretch
    {
        /** The first instant inside it. */
        public readonly DateTimeImmutable $start;

        /** The first instant after it. */
        public readonly DateTimeImmutable $end;

        /**
         * The stretch from `start` to `end`.
         *
         * @throws TypeError where either is outside the years the engine reads
         */
        public function __construct(DateTimeInterface $start, DateTimeInterface $end)
        {
        }

        /**
         * Whether `moment` is inside it.
         *
         * @throws TypeError where `moment` is outside the years the engine reads
         */
        public function holds(DateTimeInterface $moment): bool
        {
        }
    }

    /**
     * A window someone asked not to be disturbed in: from one time of day to another, every day, read
     * in their zone. A window whose end is before its start crosses midnight: `22:00-07:00` is one
     * stretch, not two. Only {@see Quiet::parse()} makes one.
     */
    final class Quiet implements Stringable
    {
        /** When it starts, in minutes from midnight. */
        public readonly int $from;

        /** When it ends, in minutes from midnight. */
        public readonly int $to;

        /** The zone the two times of day are read in, as it was named. */
        public readonly string $zone;

        private function __construct()
        {
        }

        /**
         * The window `text` describes, as `HH:MM-HH:MM`, read in `zone`, a name of the time zone
         * database. An hour may be one digit; a minute is two.
         *
         * @throws ScheduleError why it is no window
         * @throws ValueError where the time zone database names no such zone
         */
        public static function parse(#[SensitiveParameter] string $text, string $zone): self
        {
        }

        /**
         * The first stretch of the window that ends after `after`: the one `after` is inside, or else
         * the next; none before the end of the year 9999.
         *
         * @throws TypeError where `after` is outside the years the engine reads
         */
        public function stretch(DateTimeInterface $after): ?Stretch
        {
        }

        /**
         * Whether `moment` is inside the window.
         *
         * @throws TypeError as {@see Quiet::stretch()} throws
         */
        public function holds(DateTimeInterface $moment): bool
        {
        }

        /**
         * Whether `clock`'s now is inside the window, or PHP's own where none is given.
         *
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine reads
         */
        public function holdsNow(Clock|ClockInterface|null $clock = null): bool
        {
        }

        /**
         * Where `moment` is inside the window, when that stretch of it ends.
         *
         * @throws TypeError as {@see Quiet::stretch()} throws
         */
        public function ends(DateTimeInterface $moment): ?DateTimeImmutable
        {
        }

        /** The window as it is read, `HH:MM-HH:MM`. */
        public function __toString(): string
        {
        }
    }

    /**
     * A set of the days of the week: written as English's three-letter names, `Mon` to `Sun`, in any
     * case, each alone or as a range from one to another, joined by `,`. A range may run past Sunday,
     * as a week does: `Fri-Mon` is Friday to Monday. A day as a number is from Sunday as 0, as PHP's
     * `w` counts it.
     */
    final class Days implements Stringable
    {
        private function __construct()
        {
        }

        /** Every day of the week. */
        public static function every(): self
        {
        }

        /** No day. */
        public static function none(): self
        {
        }

        /**
         * The days `text` names.
         *
         * @throws ScheduleError {@see Reason::Days} where it is not names of days, alone or as ranges,
         *                       joined by `,`
         */
        public static function parse(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The set of `days`, each from Sunday as 0.
         *
         * @param list<int> $days
         *
         * @throws ValueError for a number that is no day of the week
         */
        public static function of(array $days): self
        {
        }

        /**
         * Whether `day`, from Sunday as 0, is among them.
         *
         * @throws ValueError for a number that is no day of the week
         */
        public function holds(int $day): bool
        {
        }

        /** Whether there is no day among them. */
        public function isEmpty(): bool
        {
        }

        /** The days from Monday, each run of two or more as a range: `Mon-Fri`, `Mon,Wed-Thu`. */
        public function __toString(): string
        {
        }
    }

    /** One part of a {@see Weekly} window: the hours of a day, or the whole of it, on each of a set of days. */
    final class Part implements Stringable
    {
        /** The days it is kept on. */
        public readonly Days $days;

        /**
         * When it starts and ends, in minutes from midnight, or nothing for the whole of each day.
         *
         * @var array{int, int}|null
         */
        public readonly ?array $hours;

        private function __construct()
        {
        }

        /**
         * The part `text` describes: days, as {@see Days::parse()} reads them, and after spaces or tabs
         * a window as {@see Quiet::parse()} reads one, or no window for the whole of each day.
         *
         * @throws ScheduleError why it is no part
         */
        public static function parse(#[SensitiveParameter] string $text): self
        {
        }

        /**
         * The whole of each of `days`, from its midnight to the next.
         *
         * @throws ScheduleError {@see Reason::Days} where there are none
         */
        public static function whole(Days $days): self
        {
        }

        /**
         * From `from` to `to`, in minutes from midnight, on each of `days`, into the next day where
         * `to` is before `from`.
         *
         * @throws ScheduleError {@see Reason::Days} where there are no days, {@see Reason::Time} where a
         *                       time is no minute of a day, and {@see Reason::NoWidth} where the two
         *                       are the same
         */
        public static function between(Days $days, int $from, int $to): self
        {
        }

        /** The part as it is read: its days, and its window where it has one. */
        public function __toString(): string
        {
        }
    }

    /**
     * Quiet hours on chosen days of the week, read in a zone: the union of its parts.
     * `Mon-Fri 22:00-07:00; Sat-Sun` is one stretch from Friday at 22:00 to Monday's midnight. A part
     * that crosses midnight belongs to the day it starts on.
     */
    final class Weekly implements Stringable
    {
        /**
         * The parts, as they were given.
         *
         * @var list<Part>
         */
        public readonly array $parts;

        /** The zone the days and times of day are read in, as it was named. */
        public readonly string $zone;

        private function __construct()
        {
        }

        /**
         * The window of `parts`, joined, read in `zone`. No part is no window: it holds no instant.
         *
         * @param array<Part> $parts
         *
         * @throws ScheduleError {@see Reason::Always} where the parts hold every minute of the week
         * @throws TypeError where a part is no {@see Part}
         * @throws ValueError where the time zone database names no such zone
         */
        public static function of(array $parts, string $zone): self
        {
        }

        /**
         * The window `text` describes: parts, as {@see Part::parse()} reads each, joined by `;`, read
         * in `zone`.
         *
         * @throws ScheduleError why the first part that is none is none, {@see Reason::Always} as
         *                       {@see Weekly::of()} says, and {@see Reason::TooLong} past
         *                       {@see Cron::MOST_BYTES}
         * @throws ValueError where the time zone database names no such zone
         */
        public static function parse(#[SensitiveParameter] string $text, string $zone): self
        {
        }

        /**
         * The first stretch of the window that ends after `after`: the one `after` is inside, or else
         * the next; none before the end of the year 9999, or where the window has no part.
         *
         * @throws TypeError where `after` is outside the years the engine reads
         */
        public function stretch(DateTimeInterface $after): ?Stretch
        {
        }

        /**
         * Whether `moment` is inside the window.
         *
         * @throws TypeError as {@see Weekly::stretch()} throws
         */
        public function holds(DateTimeInterface $moment): bool
        {
        }

        /**
         * Whether `clock`'s now is inside the window, or PHP's own where none is given.
         *
         * @throws TypeError where `clock` answers no date, or a date outside the years the engine reads
         */
        public function holdsNow(Clock|ClockInterface|null $clock = null): bool
        {
        }

        /**
         * Where `moment` is inside the window, when that stretch of it ends.
         *
         * @throws TypeError as {@see Weekly::stretch()} throws
         */
        public function ends(DateTimeInterface $moment): ?DateTimeImmutable
        {
        }

        /** The window as it is read: its parts, joined by `; `. */
        public function __toString(): string
        {
        }
    }
}

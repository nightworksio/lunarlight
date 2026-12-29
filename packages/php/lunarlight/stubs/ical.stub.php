<?php

// The classes ext-lunarlight registers for `ical`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ical\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ical {
    use DateTimeImmutable;
    use DateTimeInterface;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use RuntimeException;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

    /** Why a calendar is not read or not written, by the name each has in every language. */
    enum Reason: string
    {
        /** The file has more bytes than are read. */
        case TooLarge = 'too_large';

        /** A line, once its folds are joined, is longer than is read. */
        case LineTooLong = 'line_too_long';

        /** The file has more components than are read. */
        case TooManyComponents = 'too_many_components';

        /** The file has more properties than are read. */
        case TooManyProperties = 'too_many_properties';

        /** The file has more parameter values than are read. */
        case TooManyParams = 'too_many_params';

        /** Components nest deeper than is read. */
        case TooDeep = 'too_deep';

        /** A line is not UTF-8, once its folds are joined. */
        case NotText = 'not_text';

        /** A line is not a content line. */
        case Syntax = 'syntax';

        /** A component is not ended before the file is. */
        case Unclosed = 'unclosed';

        /** An `END` ends no component, or another one than the last begun. */
        case Mismatched = 'mismatched';

        /** A property stands outside every component. */
        case Outside = 'outside';

        /** The file holds no calendar at all. */
        case Empty = 'empty';

        /** A component outside every other is not a `VCALENDAR`. */
        case NotCalendar = 'not_calendar';

        /** The file holds more than the one calendar asked for. */
        case Several = 'several';

        /** A value an event is placed by cannot be read as its type, or is given twice. */
        case Value = 'value';

        /** An event has both a `DTEND` and a `DURATION`. */
        case EndAndDuration = 'end_and_duration';

        /** A `TZID` names a zone the file does not define and the lookup does not know. */
        case Zone = 'zone';

        /** A time to be written is outside the years 0 to 9999. */
        case Year = 'year';

        /** A name to be written is not letters, digits and `-`. */
        case Name = 'name';

        /** A value to be written as it is holds a control character. */
        case Control = 'control';
    }

    /**
     * Why a calendar is not read or not written: the reason, the line it is on and the limit it
     * passed. It holds nothing of the calendar, as a value in one may be anything its author wrote.
     */
    final class IcalError extends RuntimeException implements Explain
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * The line of the file it is on, counted from 1: where the content line that is refused
         * starts. Nothing for what is about the whole file, and for a refusal to write. It is no
         * `$line`, which an exception holds for the line of PHP it was made on.
         */
        public readonly ?int $fileLine;

        /** The limit passed, for a reason that is one. */
        public readonly ?int $most;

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

        /** This error, explained, as the problem `code`. */
        public function explain(Code $code): Problem
        {
        }
    }

    /**
     * How much of a calendar file is read. A file past a limit is refused with the limit named,
     * before the rest is read. Each setting answers new limits.
     */
    final class Limits
    {
        /** The most bytes of a file, that are read unless the limits say otherwise: 16 MiB. */
        public const int MOST_BYTES = 16 << 20;

        /**
         * The most bytes of one line once its folds are joined, that are read unless the limits say
         * otherwise: 256 KiB.
         */
        public const int MOST_LINE_BYTES = 256 << 10;

        /**
         * The most components, each calendar among them, that are read unless the limits say
         * otherwise.
         */
        public const int MOST_COMPONENTS = 50_000;

        /**
         * The most properties, `BEGIN` and `END` not counted, that are read unless the limits say
         * otherwise.
         */
        public const int MOST_PROPERTIES = 200_000;

        /**
         * The most parameter values, all the properties' together, that are read unless the limits
         * say otherwise.
         */
        public const int MOST_PARAMS = 1_000_000;

        /**
         * The most levels of components, a calendar being one, that are read unless the limits say
         * otherwise.
         */
        public const int MOST_DEPTH = 8;

        /** The reader's own limits, each its `MOST_` constant. */
        public function __construct()
        {
        }

        /**
         * The same limits, reading at most `bytes` bytes of a file.
         *
         * @throws ValueError where `bytes` is below 0
         */
        public function bytes(int $bytes): self
        {
        }

        /**
         * The same limits, reading at most `line_bytes` bytes of one line once its folds are
         * joined.
         *
         * @throws ValueError where `line_bytes` is below 0
         */
        public function lineBytes(int $line_bytes): self
        {
        }

        /**
         * The same limits, reading at most `components` components, each calendar among them.
         *
         * @throws ValueError where `components` is below 0
         */
        public function components(int $components): self
        {
        }

        /**
         * The same limits, reading at most `properties` properties, `BEGIN` and `END` not counted.
         *
         * @throws ValueError where `properties` is below 0
         */
        public function properties(int $properties): self
        {
        }

        /**
         * The same limits, reading at most `params` parameter values, all the properties' together.
         *
         * @throws ValueError where `params` is below 0
         */
        public function params(int $params): self
        {
        }

        /**
         * The same limits, reading at most `depth` levels of components, a calendar being one.
         *
         * @throws ValueError where `depth` is below 0
         */
        public function depth(int $depth): self
        {
        }

        /** The most bytes of a file, that are read. */
        public function mostBytes(): int
        {
        }

        /** The most bytes of one line once its folds are joined, that are read. */
        public function mostLineBytes(): int
        {
        }

        /** The most components, each calendar among them, that are read. */
        public function mostComponents(): int
        {
        }

        /** The most properties, `BEGIN` and `END` not counted, that are read. */
        public function mostProperties(): int
        {
        }

        /** The most parameter values, all the properties' together, that are read. */
        public function mostParams(): int
        {
        }

        /** The most levels of components, a calendar being one, that are read. */
        public function mostDepth(): int
        {
        }
    }

    /** The form a time is written in, which says what clock it is read by. */
    enum Form: string
    {
        /** A whole day, the same day in every zone. */
        case Date = 'date';

        /** A wall-clock time in whatever zone it is read. */
        case Floating = 'floating';

        /** A moment, written in UTC. */
        case Utc = 'utc';

        /** A wall-clock time in the zone it names. */
        case Zoned = 'zoned';
    }

    /**
     * When something starts or ends, in one of the four forms RFC 5545 writes.
     *
     * A meeting at nine in Amsterdam is {@see When::zoned()}, and stays at nine when the clocks
     * change; a moment that happened once everywhere is {@see When::utc()}; a reminder at eight
     * wherever one is is {@see When::floating()}; and a whole day is {@see When::date()}.
     */
    final class When
    {
        /** The form it is written in. */
        public readonly Form $form;

        /** Its year, on the clock it is read by: UTC's for a moment. */
        public readonly int $year;

        /** Its month, from 1. */
        public readonly int $month;

        /** Its day of the month, from 1. */
        public readonly int $day;

        /** Its hour, and 0 for a whole day. */
        public readonly int $hour;

        /** Its minute, and 0 for a whole day. */
        public readonly int $minute;

        /** Its second, and 0 for a whole day. */
        public readonly int $second;

        private function __construct()
        {
        }

        /**
         * The whole day `day` of `month` of `year`.
         *
         * @throws ValueError where there is no such day
         */
        public static function date(int $year, int $month, int $day): self
        {
        }

        /**
         * A time on the wall clock of whatever zone it is read in.
         *
         * @throws ValueError where there is no such day or time
         */
        public static function floating(
            int $year,
            int $month,
            int $day,
            int $hour,
            int $minute,
            int $second = 0,
        ): self {
        }

        /**
         * The moment `at`, written in UTC to the second.
         *
         * @throws TypeError where `at` is no date, or is outside the years the engine reads
         */
        public static function utc(DateTimeInterface $at): self
        {
        }

        /**
         * A time on the wall clock of `zone`, the name as a calendar writes it, such as
         * `Europe/Amsterdam`.
         *
         * @throws ValueError where there is no such day or time
         */
        public static function zoned(
            int $year,
            int $month,
            int $day,
            int $hour,
            int $minute,
            int $second,
            string $zone,
        ): self {
        }

        /** The name of its zone as the calendar writes it, or nothing in any other form. */
        public function zone(): ?string
        {
        }
    }

    /**
     * How long something lasts, as RFC 5545 writes it: days on a wall clock, which may be 23 or 25
     * hours long across a change of the clocks, and seconds, which are exact. One length has one
     * spelling, which it is read as a text as: `PT1H30M`, `-P1W`.
     */
    final class Duration implements Stringable
    {
        /** Its days, each a day on a wall clock. */
        public readonly int $days;

        /** Its seconds beside its days, which may be more than a day's. */
        public readonly int $seconds;

        /** Whether it runs back from what it is measured from. */
        public readonly bool $negative;

        /**
         * A length of `days` days and `seconds` seconds, before what it is measured from where
         * `negative`, as an alarm before an event is.
         *
         * @throws ValueError where `days` or `seconds` is below 0, or past what 32 bits hold
         */
        public function __construct(bool $negative, int $days, int $seconds)
        {
        }

        /** The length `text` writes, such as `-PT15M`, or nothing where it is none. */
        public static function parse(string $text): ?self
        {
        }

        /** Its one spelling. */
        public function __toString(): string
        {
        }
    }

    /** A stretch of time: a start and an end, or a start and a length. */
    final class Period
    {
        /** When it starts. */
        public readonly When $start;

        /** When it ends, where it is written with its end. */
        public readonly ?When $end;

        /** How long it lasts, where it is written with its length. */
        public readonly ?Duration $duration;

        private function __construct()
        {
        }

        /** From `start` to `end`, before which it lasts. */
        public static function ending(When $start, When $end): self
        {
        }

        /** From `start`, for `duration`. */
        public static function lasting(When $start, Duration $duration): self
        {
        }
    }

    /** A parameter of a property, its values with their quotes taken off. */
    final class Param
    {
        /** Its name, in upper case. */
        public readonly string $name;

        private function __construct()
        {
        }

        /**
         * Its values, in the order they are written. It has at least one, which may be empty.
         *
         * @return list<string>
         */
        public function values(): array
        {
        }

        /** Its first value. */
        public function value(): string
        {
        }
    }

    /** A property: its name, its parameters, and its value as it is written. */
    final class Property
    {
        /** Its name, in upper case. */
        public readonly string $name;

        /** The line it was read from, or nothing for one that was made. */
        public readonly ?int $line;

        private function __construct()
        {
        }

        /**
         * The property `name` with `value` written as it is: a URL, a code such as `PUBLISH`, or a
         * value already escaped. {@see Calendar::write()} refuses one that holds a control
         * character but the tab.
         */
        public static function raw(string $name, #[SensitiveParameter] string $value): self
        {
        }

        /** The property `name` with the text `text`, escaped, so that it never ends its line. */
        public static function text(string $name, #[SensitiveParameter] string $text): self
        {
        }

        /**
         * The property `name` with a list of texts, each escaped, `,` between them, as `CATEGORIES`
         * holds them.
         *
         * @param list<string> $texts
         */
        public static function texts(string $name, #[SensitiveParameter] array $texts): self
        {
        }

        /**
         * The same property with the parameter `name` and its `values` after the parameters it has,
         * each written so that it ends neither its line nor its parameter.
         *
         * @param list<string> $values
         */
        public function withParam(string $name, #[SensitiveParameter] array $values): self
        {
        }

        /**
         * Its parameters, in the order they are written.
         *
         * @return list<Param>
         */
        public function params(): array
        {
        }

        /** Its first parameter named `name`, in any case. */
        public function param(string $name): ?Param
        {
        }

        /** Its value as it is written. */
        public function value(): string
        {
        }

        /** The text its value says, unescaped. */
        public function asText(): string
        {
        }

        /**
         * The texts its value lists, each unescaped.
         *
         * @return list<string>
         */
        public function asTexts(): array
        {
        }
    }

    /** A component: its name, its properties and the components it holds. */
    final class Component
    {
        /** Its name, in upper case. */
        public readonly string $name;

        /** The line its `BEGIN` was read from, or nothing for one that was made. */
        public readonly ?int $line;

        /** The component `name`, such as `VTODO`, with nothing in it. */
        public function __construct(string $name)
        {
        }

        /**
         * The `VTIMEZONE` of the zone the time zone database names `zone`, by that name, for the
         * years `first` to `last`: every change of its offset in them.
         *
         * @throws ValueError where the database names no such zone
         * @throws IcalError of {@see Reason::Year} where a year is outside 0 to 9999
         */
        public static function timeZone(string $zone, int $first, int $last): self
        {
        }

        /** The same component with `property` after its properties. */
        public function withProperty(Property $property): self
        {
        }

        /** The same component holding `component` after the components it holds. */
        public function withComponent(Component $component): self
        {
        }

        /**
         * Its properties, in order.
         *
         * @return list<Property>
         */
        public function properties(): array
        {
        }

        /** Its first property named `name`, in any case. */
        public function find(string $name): ?Property
        {
        }

        /**
         * Every property named `name`, in any case, in order.
         *
         * @return list<Property>
         */
        public function findAll(string $name): array
        {
        }

        /**
         * The components it holds, in order.
         *
         * @return list<Component>
         */
        public function components(): array
        {
        }
    }

    /** How often a rule's periods come, by the word RFC 5545 writes. */
    enum Frequency: string
    {
        /** Every second. */
        case Secondly = 'SECONDLY';

        /** Every minute. */
        case Minutely = 'MINUTELY';

        /** Every hour. */
        case Hourly = 'HOURLY';

        /** Every day. */
        case Daily = 'DAILY';

        /** Every week. */
        case Weekly = 'WEEKLY';

        /** Every month. */
        case Monthly = 'MONTHLY';

        /** Every year. */
        case Yearly = 'YEARLY';
    }

    /** A day of the week, by the two letters RFC 5545 writes. */
    enum Weekday: string
    {
        /** Monday. */
        case Monday = 'MO';

        /** Tuesday. */
        case Tuesday = 'TU';

        /** Wednesday. */
        case Wednesday = 'WE';

        /** Thursday. */
        case Thursday = 'TH';

        /** Friday. */
        case Friday = 'FR';

        /** Saturday. */
        case Saturday = 'SA';

        /** Sunday. */
        case Sunday = 'SU';
    }

    /**
     * A day of the week a rule names: every one of them in a period or, with an ordinal, the first,
     * second or last of them in a month or a year. It is read as a text as the rule writes it:
     * `MO`, `-1FR`.
     */
    final class ByDay implements Stringable
    {
        /** Its day of the week. */
        public readonly Weekday $weekday;

        /**
         * Which of its weekdays, from the end where it is negative, where it names one rather than
         * every one.
         */
        public readonly ?int $ordinal;

        private function __construct()
        {
        }

        /** As the rule writes it. */
        public function __toString(): string
        {
        }
    }

    /**
     * A recurrence rule, RFC 5545's `RRULE`, every part of it, read strictly: a rule read wrongly
     * places an event on days it is not on. It is read as a text as its one spelling.
     */
    final class Rule implements Stringable
    {
        /** How often its periods come. */
        public readonly Frequency $frequency;

        /** Which of its periods it picks times out of: every one where it is 1. */
        public readonly int $interval;

        /** How many times it gives, where it counts them. */
        public readonly ?int $count;

        /** The last time it may give, where it has one. */
        public readonly ?When $until;

        /** The day its weeks start on. */
        public readonly Weekday $weekStart;

        /**
         * The rule `text` writes: `FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10`.
         *
         * @throws IcalError of {@see Reason::Value} where it is no rule
         */
        public function __construct(string $text)
        {
        }

        /**
         * The days of the week it names, `BYDAY`.
         *
         * @return list<ByDay>
         */
        public function days(): array
        {
        }

        /**
         * The seconds, `BYSECOND`.
         *
         * @return list<int>
         */
        public function seconds(): array
        {
        }

        /**
         * The minutes, `BYMINUTE`.
         *
         * @return list<int>
         */
        public function minutes(): array
        {
        }

        /**
         * The hours, `BYHOUR`.
         *
         * @return list<int>
         */
        public function hours(): array
        {
        }

        /**
         * The days of the month, from its end where they are negative, `BYMONTHDAY`.
         *
         * @return list<int>
         */
        public function monthDays(): array
        {
        }

        /**
         * The days of the year, from its end where they are negative, `BYYEARDAY`.
         *
         * @return list<int>
         */
        public function yearDays(): array
        {
        }

        /**
         * The weeks of the year, from its end where they are negative, `BYWEEKNO`.
         *
         * @return list<int>
         */
        public function weeks(): array
        {
        }

        /**
         * The months, `BYMONTH`.
         *
         * @return list<int>
         */
        public function months(): array
        {
        }

        /**
         * The places among a period's times, from their end where they are negative, `BYSETPOS`.
         *
         * @return list<int>
         */
        public function positions(): array
        {
        }

        /**
         * Its one spelling: its parts in the order RFC 5545 lists them, what it means anyway left
         * out.
         */
        public function __toString(): string
        {
        }
    }

    /** Which end of its event's time an alarm is set from, by the word RFC 5545 writes. */
    enum Related: string
    {
        /** Its start. */
        case Start = 'START';

        /** Its end. */
        case End = 'END';
    }

    /** When an alarm fires: a length before or after its event's start or end, or a moment. */
    final class Trigger
    {
        /** How long before or after it fires, where it is set from its event's time. */
        public readonly ?Duration $offset;

        /** Which end of its event's time it is set from, where it is set from one. */
        public readonly ?Related $related;

        /** The moment it fires at, where it is set at one. */
        public readonly ?DateTimeImmutable $moment;

        private function __construct()
        {
        }

        /**
         * `offset` before, where it is negative, or after the start of each time its event happens,
         * or its end where `related` says so.
         */
        public static function relative(Duration $offset, ?Related $related = null): self
        {
        }

        /**
         * The moment `moment`, the same for every time the event happens.
         *
         * @throws TypeError where `moment` is no date, or is outside the years the engine reads
         */
        public static function at(DateTimeInterface $moment): self
        {
        }
    }

    /**
     * An alarm: what it does, when it fires, how often it fires again, what it says, and everything
     * else it holds. Each `with` answers a new alarm.
     */
    final class Alarm
    {
        /** When it fires. */
        public readonly Trigger $trigger;

        /** How many times more it fires after it first does, where it repeats. */
        public readonly ?int $repeat;

        /** How far apart its repeats are, where it repeats. */
        public readonly ?Duration $every;

        /** The line its `BEGIN` was read from, or nothing for one that was made. */
        public readonly ?int $line;

        /**
         * An alarm that does `action` when `trigger` says: `DISPLAY`, `AUDIO` or `EMAIL`, in any
         * case, or a word of one program's own.
         */
        public function __construct(string $action, Trigger $trigger)
        {
        }

        /**
         * The same alarm, firing `count` times more after it first fires, `every` apart. A length
         * back is taken as the same length forward.
         *
         * @throws ValueError where `count` is below 0, or past what 32 bits hold
         */
        public function withRepeat(int $count, Duration $every): self
        {
        }

        /** The same alarm with the subject `summary`, which an `EMAIL` sends. */
        public function withSummary(#[SensitiveParameter] string $summary): self
        {
        }

        /**
         * The same alarm with the text `description`, which a `DISPLAY` shows and an `EMAIL` sends.
         */
        public function withDescription(#[SensitiveParameter] string $description): self
        {
        }

        /**
         * The same alarm with `property` after its other properties, such as an `ATTENDEE` an
         * `EMAIL` is sent to.
         */
        public function withProperty(Property $property): self
        {
        }

        /** The same alarm holding `component`. */
        public function withComponent(Component $component): self
        {
        }

        /** What it does: the word RFC 5545 writes, in upper case. */
        public function action(): string
        {
        }

        /** Its subject. */
        public function summary(): ?string
        {
        }

        /** Its text. */
        public function description(): ?string
        {
        }

        /**
         * Its other properties, as they are written, in order.
         *
         * @return list<Property>
         */
        public function extra(): array
        {
        }

        /**
         * The components it holds, in order.
         *
         * @return list<Component>
         */
        public function components(): array
        {
        }
    }

    /** Whether an event happens, by the word RFC 5545 writes. */
    enum Status: string
    {
        /** It may happen. */
        case Tentative = 'TENTATIVE';

        /** It happens. */
        case Confirmed = 'CONFIRMED';

        /** It does not happen. */
        case Cancelled = 'CANCELLED';
    }

    /** Whether an event takes the time it is at, by the word RFC 5545 writes. */
    enum Transparency: string
    {
        /** It takes the time. */
        case Opaque = 'OPAQUE';

        /** The time stays free. */
        case Transparent = 'TRANSPARENT';
    }

    /** Which times of a recurring event an override replaces, by the word RFC 5545 writes. */
    enum Range: string
    {
        /** The one time it names. */
        case This = 'THIS';

        /** That time and every later one. */
        case ThisAndFuture = 'THISANDFUTURE';
    }

    /**
     * A time an event happens at beside those its rules name: a start, which lasts as long as the
     * event does, or a period of its own.
     */
    final class Rdate
    {
        /** When it starts. */
        public readonly When $start;

        /** The period it is, where it has one of its own. */
        public readonly ?Period $period;

        private function __construct()
        {
        }
    }

    /** An event. Each `with` answers a new event. */
    final class Event
    {
        /** The moment it was written, its `DTSTAMP`. */
        public readonly ?DateTimeImmutable $stamp;

        /** Its version, which a change raises. */
        public readonly ?int $sequence;

        /** When it starts. */
        public readonly ?When $start;

        /** When it ends, where it says an end. */
        public readonly ?When $end;

        /** How long it lasts, where it says a length. */
        public readonly ?Duration $duration;

        /** Whether it happens. */
        public readonly ?Status $status;

        /** Whether it takes its time. */
        public readonly ?Transparency $transparency;

        /** The time it overrides of a recurring event, where it does. */
        public readonly ?When $recurrenceId;

        /** Which times it overrides, where it does. */
        public readonly ?Range $range;

        /** The line its `BEGIN` was read from, or nothing for one that was made. */
        public readonly ?int $line;

        /**
         * An event to be written: `uid`, the identity it keeps through every change, unique in the
         * world, such as `<id>@<host>`, and `stamp`, the moment it is written.
         *
         * @throws TypeError where `stamp` is no date, or is outside the years the engine reads
         */
        public function __construct(string $uid, DateTimeInterface $stamp)
        {
        }

        /**
         * The event `component` holds, which is a `VEVENT`.
         *
         * @throws IcalError where a time it is placed by cannot be read
         */
        public static function read(Component $component): self
        {
        }

        /**
         * The same event, raised to version `sequence`, so that a calendar replaces the event it
         * holds.
         *
         * @throws ValueError where `sequence` is below 0, or past what 32 bits hold
         */
        public function withSequence(int $sequence): self
        {
        }

        /** The same event, starting at `start`. */
        public function withStart(When $start): self
        {
        }

        /**
         * The same event, ending at `end`, before which it lasts; for an event of whole days, the
         * day after its last. It has no duration then.
         */
        public function withEnd(When $end): self
        {
        }

        /** The same event, lasting `duration`. It has no end then. */
        public function withDuration(Duration $duration): self
        {
        }

        /** The same event with the title `summary`. */
        public function withSummary(#[SensitiveParameter] string $summary): self
        {
        }

        /** The same event with the text `description`. */
        public function withDescription(#[SensitiveParameter] string $description): self
        {
        }

        /** The same event at `location`. */
        public function withLocation(#[SensitiveParameter] string $location): self
        {
        }

        /** The same event with the page `url`, written as it is. */
        public function withUrl(#[SensitiveParameter] string $url): self
        {
        }

        /** The same event with `status`. */
        public function withStatus(Status $status): self
        {
        }

        /** The same event with `transparency`. */
        public function withTransparency(Transparency $transparency): self
        {
        }

        /** The same event, repeating by `rule` beside its other rules. */
        public function withRule(Rule $rule): self
        {
        }

        /** The same event, happening at `at` too, for its usual length. */
        public function withRdate(When $at): self
        {
        }

        /** The same event, happening for `period` too. */
        public function withPeriod(Period $period): self
        {
        }

        /** The same event, not happening at `exdate`. */
        public function withExdate(When $exdate): self
        {
        }

        /**
         * The same event, an override of the time `at` of the recurring event of its `uid`, or of
         * that time and every later one where `range` says so.
         */
        public function withRecurrenceId(When $at, ?Range $range = null): self
        {
        }

        /** The same event with `property` after its other properties. */
        public function withProperty(Property $property): self
        {
        }

        /** The same event with `alarm` after its alarms. */
        public function withAlarm(Alarm $alarm): self
        {
        }

        /** The same event holding `component`. */
        public function withComponent(Component $component): self
        {
        }

        /**
         * The component that writes it, a `VEVENT`.
         *
         * @throws IcalError of {@see Reason::Year} where a time is outside the years 0 to 9999
         */
        public function toComponent(): Component
        {
        }

        /** Its identity, which every event has that RFC 5545 allows. */
        public function uid(): ?string
        {
        }

        /** Its title. */
        public function summary(): ?string
        {
        }

        /** Its text. */
        public function description(): ?string
        {
        }

        /** Where it is. */
        public function location(): ?string
        {
        }

        /** Its page. */
        public function url(): ?string
        {
        }

        /**
         * The rules it repeats by.
         *
         * @return list<Rule>
         */
        public function rules(): array
        {
        }

        /**
         * The times it happens at beside those its rules name.
         *
         * @return list<Rdate>
         */
        public function rdates(): array
        {
        }

        /**
         * The times it does not happen at.
         *
         * @return list<When>
         */
        public function exdates(): array
        {
        }

        /**
         * Its alarms, in order.
         *
         * @return list<Alarm>
         */
        public function alarms(): array
        {
        }

        /**
         * Its other properties, as they are written, in order.
         *
         * @return list<Property>
         */
        public function extra(): array
        {
        }

        /**
         * The other components it holds, in order.
         *
         * @return list<Component>
         */
        public function components(): array
        {
        }
    }

    /** How a stretch of time is taken, by the word RFC 5545 writes. */
    enum BusyType: string
    {
        /** The time is free. */
        case Free = 'FREE';

        /** The time is taken. */
        case Busy = 'BUSY';

        /** The time is not to be had, whatever is in it. */
        case BusyUnavailable = 'BUSY-UNAVAILABLE';

        /** The time may be taken. */
        case BusyTentative = 'BUSY-TENTATIVE';
    }

    /** A stretch of time and how it is taken. */
    final class BusyPeriod
    {
        /** How it is taken. */
        public readonly BusyType $kind;

        /** When it starts. */
        public readonly DateTimeImmutable $from;

        /** When it ends, the first instant after it. */
        public readonly DateTimeImmutable $until;

        /**
         * The stretch from `from` to `until`, taken as `kind` says.
         *
         * @throws TypeError where either is no date, or is outside the years the engine reads
         */
        public function __construct(BusyType $kind, DateTimeInterface $from, DateTimeInterface $until)
        {
        }
    }

    /**
     * The stretches a calendar's events take within a window, those of one type that overlap or
     * touch merged into one.
     */
    final class Busy
    {
        /**
         * Whether the bound of the work was met, so that stretches may be missing: what is missing
         * is never told apart from what is free.
         */
        public readonly bool $cutShort;

        private function __construct()
        {
        }

        /**
         * The stretches, in the order they start.
         *
         * @return list<BusyPeriod>
         */
        public function periods(): array
        {
        }
    }

    /** A calendar's answer of when it is busy, a `VFREEBUSY`. Each `with` answers a new one. */
    final class FreeBusy
    {
        /** The moment it was written. */
        public readonly ?DateTimeImmutable $stamp;

        /** The start of the time it answers for. */
        public readonly ?DateTimeImmutable $start;

        /** The end of the time it answers for. */
        public readonly ?DateTimeImmutable $end;

        /** The line its `BEGIN` was read from, or nothing for one that was made. */
        public readonly ?int $line;

        /**
         * An answer to be written: `uid`, its identity, and `stamp`, the moment it is written.
         *
         * @throws TypeError where `stamp` is no date, or is outside the years the engine reads
         */
        public function __construct(string $uid, DateTimeInterface $stamp)
        {
        }

        /**
         * The answer `component` holds, which is a `VFREEBUSY`.
         *
         * @throws IcalError where a time of it cannot be read
         */
        public static function read(Component $component): self
        {
        }

        /**
         * The same answer, for the time from `start` on.
         *
         * @throws TypeError where `start` is no date, or is outside the years the engine reads
         */
        public function withStart(DateTimeInterface $start): self
        {
        }

        /**
         * The same answer, for the time before `end`.
         *
         * @throws TypeError where `end` is no date, or is outside the years the engine reads
         */
        public function withEnd(DateTimeInterface $end): self
        {
        }

        /** The same answer with `period` after its stretches. */
        public function withPeriod(BusyPeriod $period): self
        {
        }

        /** The same answer with `property` after its other properties. */
        public function withProperty(Property $property): self
        {
        }

        /** The same answer holding `component`. */
        public function withComponent(Component $component): self
        {
        }

        /**
         * The component that writes it, a `VFREEBUSY`.
         *
         * @throws IcalError of {@see Reason::Year} where a time is outside the years 0 to 9999
         */
        public function toComponent(): Component
        {
        }

        /** Its identity. */
        public function uid(): ?string
        {
        }

        /**
         * The stretches it lists, in order.
         *
         * @return list<BusyPeriod>
         */
        public function periods(): array
        {
        }

        /**
         * Its other properties, as they are written, in order.
         *
         * @return list<Property>
         */
        public function extra(): array
        {
        }

        /**
         * The components it holds, in order.
         *
         * @return list<Component>
         */
        public function components(): array
        {
        }
    }

    /**
     * The stretch of time a calendar is asked about, from its first instant to the first after it.
     */
    final class Window
    {
        /** Its first instant. */
        public readonly DateTimeImmutable $from;

        /** The first instant after it. */
        public readonly DateTimeImmutable $until;

        /**
         * The window from `from` to `until`. A time with no zone of its own is read on the clock of
         * `floating`, a name of the time zone database, and of UTC where it is left out.
         *
         * @throws TypeError where either is no date, or is outside the years the engine reads
         * @throws ValueError where the time zone database names no zone `floating`
         */
        public function __construct(DateTimeInterface $from, DateTimeInterface $until, ?string $floating = null)
        {
        }
    }

    /** One time an event happens. */
    final class Occurrence
    {
        /** When it starts, in the form its event writes. */
        public readonly When $start;

        /** When it ends, in the form its event writes. */
        public readonly When $end;

        /** The instant it starts at. */
        public readonly DateTimeImmutable $starts;

        /** The instant it ends at. */
        public readonly DateTimeImmutable $ends;

        /**
         * The time that names it among its recurring event's, where it is one of a recurring event.
         */
        public readonly ?When $recurrenceId;

        private function __construct()
        {
        }

        /** The event it is of, or the override where one replaces it. */
        public function event(): Event
        {
        }
    }

    /** The times a calendar's events happen within a window. */
    final class Expansion
    {
        /** The most times one answer lists; past them it is cut short. */
        public const int MOST_OCCURRENCES = 10_000;

        /** Whether the bound of the work was met, so that times are missing. */
        public readonly bool $cutShort;

        private function __construct()
        {
        }

        /**
         * The times, in the order they start.
         *
         * @return list<Occurrence>
         */
        public function occurrences(): array
        {
        }
    }

    /** One instant an alarm fires at. */
    final class Firing
    {
        /** The instant. */
        public readonly DateTimeImmutable $at;

        /** The place of the alarm among its event's, from 0. */
        public readonly int $index;

        /** Which of its repeats it is, and 0 where it first fires. */
        public readonly int $repeat;

        private function __construct()
        {
        }

        /** The event the alarm is of. */
        public function event(): Event
        {
        }

        /** The alarm. */
        public function alarm(): Alarm
        {
        }

        /** The time of its event it is for, or nothing for an alarm set at a moment. */
        public function occurrence(): ?Occurrence
        {
        }
    }

    /** The instants a calendar's alarms fire at within a window. */
    final class Alarms
    {
        /** The most firings one answer lists; past them it is cut short. */
        public const int MOST_FIRINGS = 10_000;

        /** Whether the bound of the work was met, so that firings are missing. */
        public readonly bool $cutShort;

        private function __construct()
        {
        }

        /**
         * The firings, in order.
         *
         * @return list<Firing>
         */
        public function fired(): array
        {
        }
    }

    /**
     * A calendar: its own properties, such as who made it, and the events and other components it
     * holds. Each `with` answers a new calendar.
     *
     * A `TZID` is read as the calendar's own `VTIMEZONE` defines it, or else by the time zone
     * database. `$zones` says otherwise: a callable that is handed the name as the calendar writes
     * it, and answers the database's name for it, or null where it is of no zone.
     */
    final class Calendar
    {
        /**
         * A calendar to be written, made by `product`, its `PRODID`, unique to the product and its
         * maker, such as `-//Example//Shop//EN`.
         */
        public function __construct(string $product)
        {
        }

        /**
         * The one calendar `bytes` holds, read within `limits`, the reader's own where they are
         * left out.
         *
         * @throws IcalError that says which limit the file passed or what in it is not RFC 5545,
         *                   and on which line; of {@see Reason::Several} where it holds more than
         *                   one calendar
         */
        public static function read(#[SensitiveParameter] string $bytes, ?Limits $limits = null): self
        {
        }

        /**
         * Every calendar `bytes` holds, one after another, read within `limits`, the reader's own
         * where they are left out.
         *
         * @return list<self>
         * @throws IcalError that says which limit the file passed or what in it is not RFC 5545,
         *                   and on which line
         */
        public static function readAll(#[SensitiveParameter] string $bytes, ?Limits $limits = null): array
        {
        }

        /**
         * The same calendar with `property` after its own properties, such as `METHOD` or
         * `X-WR-CALNAME`.
         */
        public function withProperty(Property $property): self
        {
        }

        /** The same calendar holding `component` after the components it holds. */
        public function withComponent(Component $component): self
        {
        }

        /**
         * The same calendar holding `event` after the components it holds.
         *
         * @throws IcalError of {@see Reason::Year} where a time is outside the years 0 to 9999
         */
        public function withEvent(Event $event): self
        {
        }

        /**
         * The same calendar holding `free_busy` after the components it holds.
         *
         * @throws IcalError of {@see Reason::Year} where a time is outside the years 0 to 9999
         */
        public function withFreeBusy(FreeBusy $free_busy): self
        {
        }

        /**
         * The same calendar with a `VTIMEZONE` for each zone its events name that it does not
         * define, for the years their times are in.
         *
         * @param (callable(string): ?string)|null $zones
         * @throws IcalError of {@see Reason::Zone} where a name is of no zone, and of
         *                   {@see Reason::Year} where a time is outside the years 0 to 9999
         * @throws TypeError where `zones` is no callable or answers neither null nor a string, and
         *                   what it throws, as it is
         */
        public function withTimeZones(?callable $zones = null): self
        {
        }

        /** The component it is, its properties and all it holds. */
        public function component(): Component
        {
        }

        /**
         * Each event it holds, in order.
         *
         * @return list<Event>
         * @throws IcalError for the first event that cannot be read
         */
        public function events(): array
        {
        }

        /**
         * Each free/busy answer it holds, in order.
         *
         * @return list<FreeBusy>
         * @throws IcalError for the first that cannot be read
         */
        public function freeBusy(): array
        {
        }

        /**
         * The times its events happen within `window`, in the order they start, each recurrence
         * expanded on the wall clock of its start.
         *
         * @param (callable(string): ?string)|null $zones
         * @throws IcalError where an event cannot be read, of {@see Reason::Zone} where a name is
         *                   of no zone among them
         * @throws TypeError where `zones` is no callable or answers neither null nor a string, and
         *                   what it throws, as it is
         */
        public function occurrences(Window $window, ?callable $zones = null): Expansion
        {
        }

        /**
         * The instants its events' alarms fire at within `window`, in order, each with its repeats.
         * A cancelled event's do not fire.
         *
         * @param (callable(string): ?string)|null $zones
         * @throws IcalError where an event cannot be read, of {@see Reason::Zone} where a name is
         *                   of no zone among them
         * @throws TypeError where `zones` is no callable or answers neither null nor a string, and
         *                   what it throws, as it is
         */
        public function alarms(Window $window, ?callable $zones = null): Alarms
        {
        }

        /**
         * The stretches its events take within `window`: what a booking page leaves out of the
         * times it offers.
         *
         * @param (callable(string): ?string)|null $zones
         * @throws IcalError where an event cannot be read, of {@see Reason::Zone} where a name is
         *                   of no zone among them
         * @throws TypeError where `zones` is no callable or answers neither null nor a string, and
         *                   what it throws, as it is
         */
        public function busy(Window $window, ?callable $zones = null): Busy
        {
        }

        /**
         * The file it is written as: content lines folded at 75 octets of UTF-8, each ended with
         * `\r\n`.
         *
         * @throws IcalError of {@see Reason::Name} where a name is not letters, digits and `-`, and
         *                   of {@see Reason::Control} where a value written as it is holds a
         *                   control character but the tab
         */
        public function write(): string
        {
        }
    }

    /**
     * How a content line is folded and a text escaped, for a caller that writes one itself. Of
     * static methods alone.
     */
    final class Text
    {
        /** The most octets of UTF-8 a piece of a folded line has. */
        public const int MOST_LINE_OCTETS = 75;

        private function __construct()
        {
        }

        /** `text` as a value of type `TEXT` writes it, so that nothing in it ends its line. */
        public static function escaped(#[SensitiveParameter] string $text): string
        {
        }

        /** The text the value `value` says. */
        public static function unescaped(#[SensitiveParameter] string $value): string
        {
        }

        /**
         * `line` folded: a break before each character that would take a piece past
         * {@see Text::MOST_LINE_OCTETS}.
         */
        public static function fold(#[SensitiveParameter] string $line): string
        {
        }
    }
}

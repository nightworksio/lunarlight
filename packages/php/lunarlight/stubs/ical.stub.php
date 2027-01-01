<?php

// The classes ext-lunarlight registers for `ical`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ical\`: why a calendar is not read, the limits it is read by, its times,
// durations and periods, and its parameters, properties and components. The stubs of `ical` are a
// file for each part of it, this one and `ical-<part>.stub.php`. A plain value is a `readonly`
// property, which the extension serves by a getter. It is never loaded: the extension defines these
// classes. The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Ical {
    use DateTimeInterface;
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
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

        /**
         * An event to be written has a rule but no start, or a time it recurs at that is not of its
         * start's kind.
         */
        case Recurrence = 'recurrence';

        /**
         * The calendar has more times than are worked out, so what is known of when it is busy may
         * not be all.
         */
        case CutShort = 'cut_short';
    }

    /**
     * Why a calendar is not read or not written: the reason, where it is and the limit it passed.
     * It holds nothing of the calendar, as a value in one may be anything its author wrote.
     */
    final class IcalError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * Where it is, in bytes from the start of the file, a byte order mark counted: the first
         * byte of the content line that is refused. Nothing for what is about the whole file, and
         * for a refusal to write.
         */
        public readonly ?int $at;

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
         * The same limits, reading at most `lineBytes` bytes of one line once its folds are
         * joined.
         *
         * @throws ValueError where `lineBytes` is below 0
         */
        public function lineBytes(int $lineBytes): self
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

        /**
         * The byte its content line starts at, from the start of the file, or nothing for one that
         * was made.
         */
        public readonly ?int $at;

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

        /**
         * The byte its `BEGIN` starts at, from the start of the file, or nothing for one that was
         * made.
         */
        public readonly ?int $at;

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
}

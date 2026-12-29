<?php

// The classes ext-lunarlight registers for `ical`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ical\`: a recurrence rule, and an alarm and the trigger it fires by.
// The stubs of `ical` are a file for each part of it, `ical.stub.php` and `ical-<part>.stub.php`.
// A plain value is a `readonly` property, which the extension serves by a getter. It is never
// loaded: the extension defines these classes. The extension's `tests/StubTest.php` holds each
// class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ical {
    use DateTimeImmutable;
    use DateTimeInterface;
    use SensitiveParameter;
    use Stringable;
    use TypeError;
    use ValueError;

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
}

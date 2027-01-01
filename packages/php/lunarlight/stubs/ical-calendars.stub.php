<?php

// The classes ext-lunarlight registers for `ical`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ical\`: a calendar, the window it is asked about, the occurrences and
// alarm firings in it, and its text folded. The stubs of `ical` are a file for each part of it,
// `ical.stub.php` and `ical-<part>.stub.php`. A plain value is a `readonly` property, which the
// extension serves by a getter. It is never loaded: the extension defines these classes. The
// extension's `tests/StubTest.php` holds each class, property and method here to the extension's
// own.

declare(strict_types=1);

namespace Lunarlight\Ical {
    use DateTimeImmutable;
    use DateTimeInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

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
         * The window from `from` to `until`, each a date or a whole number of nanoseconds from 1970
         * in UTC, which holds a part of a microsecond no date does. A time with no zone of its own
         * is read on the clock of `floating`, a name of the time zone database, and of UTC where it
         * is left out.
         *
         * @throws TypeError where either is neither, or is outside the years the engine reads
         * @throws ValueError where the time zone database names no zone `floating`
         */
        public function __construct(
            DateTimeInterface|int $from,
            DateTimeInterface|int $until,
            ?string $floating = null,
        ) {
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

        /**
         * Why each event that is passed over cannot be read, with its line, in the order of the
         * file.
         *
         * @var list<IcalError>
         */
        public readonly array $unread;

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

        /**
         * The same, read strictly: refused where an event is passed over.
         *
         * @throws IcalError why the first event of the file that cannot be read is not
         */
        public function strict(): self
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
        /** The most firings one answer lists, the earliest; past them it is cut short. */
        public const int MOST_FIRINGS = 10_000;

        /**
         * The most instants one answer works out for its alarms, in the window or not, before it is
         * cut short.
         */
        public const int MOST_FIRINGS_TRIED = 1_000_000;

        /**
         * Why each event that is passed over cannot be read, with its line, in the order of the
         * file.
         *
         * @var list<IcalError>
         */
        public readonly array $unread;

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

        /**
         * The same, read strictly: refused where an event is passed over.
         *
         * @throws IcalError why the first event of the file that cannot be read is not
         */
        public function strict(): self
        {
        }
    }

    /**
     * The events of a calendar: each that can be read, in order, and why each other cannot. A
     * calendar holds the invitations of strangers, so one event that cannot be read hides no other.
     */
    final class Events
    {
        /**
         * Why each event that is passed over cannot be read, with its line, in the order of the
         * file.
         *
         * @var list<IcalError>
         */
        public readonly array $unread;

        private function __construct()
        {
        }

        /**
         * Each event that can be read, in the order of the file.
         *
         * @return list<Event>
         */
        public function events(): array
        {
        }

        /**
         * Every event, read strictly: refused where one is passed over.
         *
         * @return list<Event>
         * @throws IcalError why the first event of the file that cannot be read is not
         */
        public function strict(): array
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
         * @throws IcalError of {@see Reason::Recurrence} where it has a rule but no start, or a time
         *                   it recurs at that is not of its start's kind, which a reader refuses;
         *                   and of {@see Reason::Year} where a time is outside the years 0 to 9999
         */
        public function withEvent(Event $event): self
        {
        }

        /**
         * The same calendar holding `freeBusy` after the components it holds.
         *
         * @throws IcalError of {@see Reason::Year} where a time is outside the years 0 to 9999
         */
        public function withFreeBusy(FreeBusy $freeBusy): self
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

        /** The events it holds, each that can be read and why each other cannot. */
        public function events(): Events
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
         * expanded on the wall clock of its start. An event that cannot be read, or that names a
         * zone nobody knows, is passed over, and `unread` says why.
         *
         * @param (callable(string): ?string)|null $zones
         * @throws TypeError where `zones` is no callable or answers neither null nor a string, and
         *                   what it throws, as it is
         */
        public function occurrences(Window $window, ?callable $zones = null): Expansion
        {
        }

        /**
         * The instants its events' alarms fire at within `window`, in order, each with its repeats.
         * A cancelled event's do not fire, and neither do those of an event `occurrences` passes
         * over.
         *
         * @param (callable(string): ?string)|null $zones
         * @throws TypeError where `zones` is no callable or answers neither null nor a string, and
         *                   what it throws, as it is
         */
        public function alarms(Window $window, ?callable $zones = null): Alarms
        {
        }

        /**
         * The stretches its events take within `window`: what a booking page leaves out of the
         * times it offers. Nobody knows what time an event `occurrences` passes over takes, so
         * `periods` then throws rather than call it free, and `atLeast` is what is known to be
         * taken.
         *
         * @param (callable(string): ?string)|null $zones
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

        /**
         * The most values a written `FREEBUSY`, or a zone's `RDATE`, holds; a longer list is written
         * as several properties, so that no line passes the one a reader reads.
         */
        public const int MOST_VALUES_OF_A_PROPERTY = 50;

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

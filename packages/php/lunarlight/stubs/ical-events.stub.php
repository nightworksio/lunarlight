<?php

// The classes ext-lunarlight registers for `ical`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Ical\`: an event, and free and busy time. The stubs of `ical` are a
// file for each part of it, `ical.stub.php` and `ical-<part>.stub.php`. A plain value is a
// `readonly` property, which the extension serves by a getter. It is never loaded: the extension
// defines these classes. The extension's `tests/StubTest.php` holds each class, property and method
// here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Ical {
    use DateTimeImmutable;
    use DateTimeInterface;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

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
         * @throws IcalError of {@see Reason::Recurrence} where it has a rule but no start, or a time
         *                   it recurs at that is not of its start's kind, which a reader refuses;
         *                   and of {@see Reason::Year} where a time is outside the years 0 to 9999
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
         * When it starts, in nanoseconds from 1970, which holds a part of a microsecond `from` does
         * not: a stretch cut to a window ends where the window does. `null` where an int holds no
         * such number, before 1677 or after 2262.
         */
        public readonly ?int $fromNanoseconds;

        /** When it ends, in nanoseconds from 1970, as `fromNanoseconds` is. */
        public readonly ?int $untilNanoseconds;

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
         * Why each event that is passed over cannot be read, with its line, in the order of the
         * file.
         *
         * @var list<IcalError>
         */
        public readonly array $unread;

        /** Whether the bound of the work was met, so that stretches may be missing. */
        public readonly bool $cutShort;

        private function __construct()
        {
        }

        /**
         * The stretches, in the order they start: all of them, so that what is in none of them is
         * free.
         *
         * @return list<BusyPeriod>
         * @throws IcalError where one may be missing: why the first event of the file that cannot be
         *                   read is not, or of {@see Reason::CutShort} where the bound of the work
         *                   was met
         */
        public function periods(): array
        {
        }

        /**
         * The stretches known to be taken, whatever is missing. Where `unread` has any, or it is
         * `cutShort`, a time in none of them may be taken too, and is not to be called free without
         * saying so.
         *
         * @return list<BusyPeriod>
         */
        public function atLeast(): array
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
}

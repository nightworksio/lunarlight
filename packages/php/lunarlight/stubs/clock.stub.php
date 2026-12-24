<?php

// The classes ext-lunarlight registers for `clock`, as PHP declares them, for an analysis and for
// an editor, under `Lunarlight\Clock\`. It is never loaded: the extension defines these classes.
// The extension's `tests/StubTest.php` holds each class, property and method here to the
// extension's own.

declare(strict_types=1);

namespace Lunarlight\Clock {
    use DateTimeImmutable;
    use DateTimeInterface;
    use TypeError;
    use ValueError;

    /**
     * The current instant, which a component is told by what an application hands it: a component
     * that asks the operating system for the time cannot be tested at a chosen instant.
     *
     * Its one method is the one of PSR-20's `ClockInterface`, so one class of an application's can
     * be both. Nothing here promises that a later call answers a later instant: a host steps its
     * wall clock back, and a component that measures how long something took compares two answers
     * and treats a negative difference as none.
     */
    interface Clock
    {
        public function now(): DateTimeImmutable;
    }

    /** The time of the host, in UTC, to the microsecond. */
    final class SystemClock implements Clock
    {
        public function __construct()
        {
        }

        public function now(): DateTimeImmutable
        {
        }
    }

    /**
     * A clock that stands still until it is set or moved: for a test, which has to know the time
     * its code reads. It tells an instant from -9999-01-02T01:59:59Z to
     * 9999-12-30T22:00:00.999999Z, which is a time in every zone, in UTC, to the microsecond.
     */
    final class StoppedClock implements Clock
    {
        /** @throws TypeError where `at` is no date or outside the instants it tells */
        public function __construct(DateTimeInterface $at)
        {
        }

        public function now(): DateTimeImmutable
        {
        }

        /**
         * It tells `at` from now on, forwards or back, as a host does that sets its own clock.
         *
         * @throws TypeError where `at` is no date or outside the instants it tells, and then it
         *                   tells the time it told
         */
        public function set(DateTimeInterface $at): void
        {
        }

        /**
         * It tells the time `milliseconds` later, or earlier where that is below zero.
         *
         * @throws ValueError where that time is outside the instants it tells, and then it tells
         *                    the time it told
         */
        public function advance(int $milliseconds): void
        {
        }
    }
}

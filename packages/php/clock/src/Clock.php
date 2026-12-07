<?php

declare(strict_types=1);

namespace Lunarlight\Clock;

use DateTimeImmutable;

/**
 * The current instant.
 *
 * A component that asks the operating system for the time cannot be tested at a chosen instant,
 * so the time is handed in. It is asked as a PSR-20 clock is asked, so one class can be both,
 * without this package needing PSR-20.
 *
 * Nothing here promises that a later call answers a later instant. A wall clock is set by its
 * host, and a host steps it back. A component that measures how long something took compares two
 * answers and treats a negative difference as none.
 */
interface Clock
{
    public function now(): DateTimeImmutable;
}

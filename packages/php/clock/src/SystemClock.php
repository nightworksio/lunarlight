<?php

declare(strict_types=1);

namespace Lunarlight\Clock;

use DateTimeImmutable;
use DateTimeZone;

/** The time of the machine, in UTC: the instant has no zone, and a caller that needs one sets it. */
final readonly class SystemClock implements Clock
{
    public function now(): DateTimeImmutable
    {
        return new DateTimeImmutable('now', new DateTimeZone('UTC'));
    }
}

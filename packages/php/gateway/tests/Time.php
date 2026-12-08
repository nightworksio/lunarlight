<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use DateTimeImmutable;

/** The instants a test tells a session. */
final class Time
{
    /** The instant `milliseconds` after 1970 began. */
    public static function at(int $milliseconds): DateTimeImmutable
    {
        return DateTimeImmutable::createFromTimestamp(
            intdiv($milliseconds, 1000),
        )->setMicrosecond($milliseconds % 1000 * 1000);
    }
}

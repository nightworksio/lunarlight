<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use DateTimeImmutable;
use DateTimeZone;
use Lunarlight\Cassette\Clock;

/**
 * The time of the machine, for a recorder that is given no clock.
 *
 * @internal
 */
final class SystemClock implements Clock
{
    public function now(): DateTimeImmutable
    {
        return new DateTimeImmutable('now', new DateTimeZone('UTC'));
    }
}

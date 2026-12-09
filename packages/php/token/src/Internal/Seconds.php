<?php

declare(strict_types=1);

namespace Lunarlight\Token\Internal;

use DateTimeImmutable;
use DateTimeInterface;
use DateTimeZone;

/**
 * The whole seconds a token writes its times in.
 *
 * @internal
 */
final class Seconds
{
    /**
     * The whole second `now` is in, rounded down: half a second before 1970 is in its last second,
     * not its first. PHP keeps the microseconds of an instant as a part that is never negative, so
     * its timestamp is that second already.
     */
    public static function of(DateTimeInterface $now): int
    {
        return $now->getTimestamp();
    }

    /** The instant `second` seconds after 1970, in UTC. */
    public static function at(int $second): DateTimeImmutable
    {
        return new DateTimeImmutable('@' . $second)->setTimezone(new DateTimeZone('UTC'));
    }
}

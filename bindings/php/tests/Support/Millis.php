<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use DateTimeImmutable;
use RuntimeException;

/** Instants as milliseconds after 1970, as the vectors of a session write each one. */
final class Millis
{
    /** The instant `millis` milliseconds after 1970 names, a whole millisecond before 1970 included. */
    public static function at(int $millis): DateTimeImmutable
    {
        [$seconds, $part] = [intdiv($millis, 1000), $millis % 1000];
        if ($part < 0) {
            [$seconds, $part] = [$seconds - 1, $part + 1000];
        }

        $at = DateTimeImmutable::createFromFormat('U u', \sprintf('%d %06d', $seconds, $part * 1000));

        return $at === false ? throw new RuntimeException("no instant {$millis}") : $at;
    }

    /** `instant` in milliseconds after 1970, or `null` where there is none. */
    public static function of(?DateTimeImmutable $instant): ?int
    {
        return $instant === null
            ? null
            : $instant->getTimestamp() * 1000 + intdiv((int) $instant->format('u'), 1000);
    }
}

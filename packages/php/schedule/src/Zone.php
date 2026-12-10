<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use DateTimeImmutable;
use DateTimeZone;
use SensitiveParameter;

/**
 * A wall-clock time in a zone as the one instant it stands for, the times the clocks skip and
 * repeat included, as the Rust crate's `instant` answers it.
 *
 * Twice a year in many zones a wall clock does not name one instant. A time the clocks repeat
 * happens the first time it is reached, whoever asks. A time the clocks skip is read as a
 * {@see Gap} says: at the instant they jump, as every schedule and window here reads it, or with
 * the offset from before the gap, as RFC 5545 places a calendar's times. The conversion is left
 * to the zone's rules as the time zone database writes them, never to arithmetic on an offset,
 * which would be an hour wrong for half of every year.
 */
final class Zone
{
    /** The first and the last instant, in seconds from 1970, that the Rust crate's `jiff` holds. */
    private const int FIRST = -377_705_023_201;

    private const int LAST = 253_402_207_200;

    /** How far either side of a wall clock its zone's offsets are looked for: past any zone's offset. */
    private const int REACH = 2 * 86_400;

    /** The instant `wall` stands for in `zone`, in seconds from 1970, or nothing outside what `jiff` holds. */
    public static function instant(DateTimeZone $zone, Wall $wall, Gap $gap): ?int
    {
        $local = $wall->seconds();
        $listed = $zone->getTransitions($local - self::REACH, $local + self::REACH);
        $transitions = [];
        foreach ($listed === false ? [] : $listed as $transition) {
            $transitions[] = [$transition['ts'], $transition['offset']];
        }
        // A zone that is an offset alone has no transitions to list.
        if ($transitions === []) {
            $transitions[] = [$local, self::offset($zone, $local)];
        }
        $instants = [];
        foreach (array_unique(array_column($transitions, 1)) as $offset) {
            $instant = $local - $offset;
            if (self::offset($zone, $instant) === $offset) {
                $instants[] = $instant;
            }
        }
        if ($instants === []) {
            [$jump, $before] = self::jump($transitions, $local);
            $instants[] = $gap === Gap::Jump ? $jump : $local - $before;
        }
        $instant = min($instants);

        return $instant >= self::FIRST && $instant <= self::LAST ? $instant : null;
    }

    /** The offset of `zone` at `instant`, in seconds. */
    private static function offset(DateTimeZone $zone, int $instant): int
    {
        return $zone->getOffset(new DateTimeImmutable("@{$instant}"));
    }

    /**
     * The instant the clocks jump over the wall clock `local`, the transition whose offset rises
     * past it, and the offset from before it.
     *
     * It is asked only of a wall clock no offset of the zone reaches, which is one the clocks skip,
     * and the transition that skips it is listed, as the list reaches further either side than any
     * offset. So one transition is found, and the first of the list, which no offset rises to, is
     * never what is answered.
     *
     * @param non-empty-list<array{int, int}> $transitions each instant the offset changes, and the offset from it
     *
     * @return array{int, int} the instant of the jump, and the offset before it
     */
    private static function jump(#[SensitiveParameter] array $transitions, int $local): array
    {
        // The first transition is where the offset is the one it is from, so no clock jumps there.
        [$jump, $before] = array_shift($transitions);
        $found = [$jump, $before];
        foreach ($transitions as [$instant, $after]) {
            if ($local >= $instant + $before && $local < $instant + $after) {
                $found = [$instant, $before];
            }
            $before = $after;
        }

        return $found;
    }
}

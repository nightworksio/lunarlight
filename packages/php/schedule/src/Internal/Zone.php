<?php

declare(strict_types=1);

namespace Lunarlight\Schedule\Internal;

use DateTimeImmutable;
use DateTimeZone;
use SensitiveParameter;

/**
 * A wall-clock minute in a zone as the one instant it stands for, the times the clocks skip and
 * repeat included, as the Rust crate answers it: a time the clocks skip happens at the instant
 * they jump, and one they repeat the first time it is reached.
 *
 * @internal
 */
final class Zone
{
    /**
     * The first whole minute and the last instant, in seconds from 1970, that the Rust crate's `jiff`
     * holds. Its first instant is a second before that minute, which no wall clock stands for: a
     * wall clock is a whole minute, and no zone's offset then is a whole minute and a second.
     */
    private const int FIRST = -377_705_023_200;

    private const int LAST = 253_402_207_200;

    /** How far either side of a wall clock its zone's offsets are looked for: past any zone's offset. */
    private const int REACH = 2 * 86_400;

    /** The instant `wall` stands for in `zone`, in seconds from 1970, or nothing outside what `jiff` holds. */
    public static function instant(DateTimeZone $zone, Wall $wall): ?int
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
        $instant = $instants === [] ? self::jump($transitions, $local) : min($instants);

        return $instant >= self::FIRST && $instant <= self::LAST ? $instant : null;
    }

    /** The offset of `zone` at `instant`, in seconds. */
    private static function offset(DateTimeZone $zone, int $instant): int
    {
        return $zone->getOffset(new DateTimeImmutable("@{$instant}"));
    }

    /**
     * The instant the clocks jump over the wall clock `local`: the transition whose offset rises
     * past it.
     *
     * It is asked only of a wall clock no offset of the zone reaches, which is one the clocks skip,
     * and the transition that skips it is listed, as the list reaches further either side than any
     * offset. So one transition is found, and the first of the list, which no offset rises to, is
     * never what is answered.
     *
     * @param non-empty-list<array{int, int}> $transitions each instant the offset changes, and the offset from it
     */
    private static function jump(#[SensitiveParameter] array $transitions, int $local): int
    {
        // The first transition is where the offset is the one it is from, so no clock jumps there.
        [$jump, $before] = array_shift($transitions);
        foreach ($transitions as [$instant, $after]) {
            if ($local >= $instant + $before && $local < $instant + $after) {
                $jump = $instant;
            }
            $before = $after;
        }

        return $jump;
    }
}

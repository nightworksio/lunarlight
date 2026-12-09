<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use DateTimeImmutable;
use DateTimeZone;
use Generator;
use Lunarlight\Clock\Clock;
use Lunarlight\Schedule\Internal\Wall;
use Lunarlight\Schedule\Internal\Zone;

/**
 * A {@see Cron} read in a zone: the instants it fires at.
 *
 * The zone is carried with the expression, so nothing can ask when a job runs without saying
 * whose clock it runs by. A minute the clocks skip fires at the instant they jump, once however
 * many such minutes the expression names, and a minute they repeat fires the first time it is
 * reached, as the Rust crate answers both.
 */
final readonly class Schedule
{
    public function __construct(public Cron $cron, public DateTimeZone $zone) {}

    /** The first instant it fires at after `after`, in UTC, or nothing before the end of the year 9999. */
    public function nextAfter(DateTimeImmutable $after): ?DateTimeImmutable
    {
        $seconds = $after->getTimestamp();
        // Each way of reaching no instant, the last minute that is read among them, ends the loop.
        for ($from = Wall::of($this->zone, $after); $from !== null; $from = $wall->nextMinute()) {
            $wall = $this->cron->nextWall($from);
            $at = $wall === null ? null : Zone::instant($this->zone, $wall);
            if ($wall === null || $at === null) {
                break;
            }
            // A minute reached no later than `after` is passed over: the one `after` falls in, and a
            // minute the clocks repeat, which is reached first before `after` where `after` is in
            // its second pass, and does not fire again.
            if ($at > $seconds) {
                return new DateTimeImmutable("@{$at}");
            }
        }

        return null;
    }

    /** The first instant it fires at after `clock`'s now. */
    public function next(Clock $clock): ?DateTimeImmutable
    {
        return $this->nextAfter($clock->now());
    }

    /**
     * Every instant it fires at after `after`, in order. It ends only at the end of the year 9999,
     * so a caller bounds it.
     *
     * @return Generator<int, DateTimeImmutable>
     */
    public function fires(DateTimeImmutable $after): Generator
    {
        for ($at = $this->nextAfter($after); $at !== null; $at = $this->nextAfter($at)) {
            yield $at;
        }
    }
}

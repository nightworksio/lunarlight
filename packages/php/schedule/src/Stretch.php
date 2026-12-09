<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

use DateTimeImmutable;

/** One stretch of a {@see Quiet} window, as instants: from its start, which it holds, to its end, which it does not. */
final readonly class Stretch
{
    public function __construct(
        /** The first instant inside it, in UTC. */
        public DateTimeImmutable $start,
        /** The first instant after it, in UTC. */
        public DateTimeImmutable $end,
    ) {}

    /** Whether `at` is inside it. */
    public function holds(DateTimeImmutable $at): bool
    {
        return $this->start <= $at && $at < $this->end;
    }
}

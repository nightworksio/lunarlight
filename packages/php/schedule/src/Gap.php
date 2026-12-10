<?php

declare(strict_types=1);

namespace Lunarlight\Schedule;

/**
 * What a wall-clock time the clocks skip stands for, as the Rust crate's `Gap` names it.
 *
 * A time the clocks repeat is the first time it is reached whichever is chosen.
 */
enum Gap: string
{
    /**
     * The instant the clocks jump over it, once however many skipped times are asked for: a job
     * set for half past two on the night the clocks go from two to three runs at three. Every
     * schedule and window of this package reads its times so.
     */
    case Jump = 'jump';
    /**
     * The time read with the offset from before the gap, so it moves on by the gap's length: half
     * past two is half past three. RFC 5545 places a calendar's times so (its section 3.3.5).
     */
    case Shift = 'shift';
}

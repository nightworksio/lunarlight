<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use Lunarlight\Backoff\Internal\Waits;
use ValueError;

/**
 * How long to wait before trying again: {@see Backoff::$first} after the first failure, doubled
 * after each failure in a row, up to {@see Backoff::$longest}, in milliseconds.
 *
 * A success starts the waits from the first again, so a client that was served for an hour and
 * failed waits as little as one that never failed. One that keeps failing asks less and less often.
 *
 * With {@see Backoff::$jitter}, each wait falls between half of it and all of it, so clients that
 * failed together do not all try again at once. Where it falls is worked out in whole milliseconds
 * from a draw of 16 bits, so every language waits alike for the same draw:
 *
 *     wait  = first × 2^failures, held to longest, in whole milliseconds
 *     half  = wait ÷ 2, rounded down
 *     moved = half + half × draw ÷ 65,536, rounded down
 *
 * Where no draw can be made, the wait is not moved.
 */
final readonly class Backoff
{
    /**
     * The longest wait, in milliseconds: 2^53 − 1, some 285,000 years, the most a TypeScript
     * number holds exactly, so that both languages work a wait out alike.
     */
    public const int MOST = 9_007_199_254_740_991;

    /** The most failures in a row a wait is asked for: what 32 bits hold, as in Rust. */
    public const int MOST_FAILURES = 0xFFFF_FFFF;

    /**
     * @throws ValueError where `first` or `longest` is below 0 or above {@see Backoff::MOST}
     */
    public function __construct(
        /** The wait after the first failure, in milliseconds. */
        public int $first,
        /** The longest wait, in milliseconds. One shorter than the first is taken as the first. */
        public int $longest,
        /** Whether each wait falls between half of it and all of it. */
        public bool $jitter,
    ) {
        Waits::check($first, 'the first wait');
        Waits::check($longest, 'the longest wait');
    }

    /**
     * A second at first, a minute at most, jittered: a client that lost its connection is back
     * within a second, and a service that is down is asked once a minute by each client, spread
     * across the minute.
     */
    public static function standard(): self
    {
        return new self(1000, 60_000, true);
    }

    /**
     * The wait, in milliseconds, after `failures` failures in a row, less one: 0 for the first,
     * moved by `draw` as the rule above works it out.
     *
     * @throws ValueError where `failures` is below 0 or above {@see Backoff::MOST_FAILURES}, or
     *                    `draw` is not from 0 to 65,535
     */
    public function wait(int $failures, ?int $draw): int
    {
        if ($failures < 0 || $failures > self::MOST_FAILURES) {
            throw new ValueError("the failures in a row are a count from 0 to 4294967295, not {$failures}");
        }
        if ($draw !== null) {
            Waits::draw($draw);
        }
        $longest = max($this->longest, $this->first);
        // Two to the power of 32 or more does not fit the 32 bits Rust counts it in, and is longer
        // than any longest wait in any case.
        $wait = $longest;
        if ($failures < 32) {
            $times = 1 << $failures;
            if ($this->first <= intdiv(self::MOST, $times)) {
                $wait = min($this->first * $times, $longest);
            }
        }
        if (!$this->jitter || $draw === null) {
            return $wait;
        }
        $half = intdiv($wait, 2);

        return $half + Draw::share($half, $draw);
    }
}

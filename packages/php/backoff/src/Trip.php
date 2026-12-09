<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use Lunarlight\Backoff\Internal\Waits;
use ValueError;

/**
 * When a {@see Breaker} opens and how long it stays open: what a breaker is held to, written in
 * code, while the breaker itself is kept in a store.
 *
 * It opens after {@see Trip::$failures} failures in a row, each about a target other than the one
 * before, and pauses for the {@see Trip::$pause}'s waits: the first after it opens, doubled each
 * time it opens again without a success in between. Once a pause is over one request at a time is
 * let through as a trial, which holds the breaker for at most {@see Trip::$trial} milliseconds.
 */
final readonly class Trip
{
    /**
     * @throws ValueError where `failures` is not from 0 to {@see Backoff::MOST_FAILURES}, or
     *                    `trial` from 0 to {@see Backoff::MOST}
     */
    public function __construct(
        /** How many failures in a row open the breaker. None is taken as one. */
        public int $failures,
        /**
         * How long it stays open: the first wait after it opens, the next after it opens again, and
         * so on. Where it is jittered, each pause is moved by the draw the breaker is given.
         */
        public Backoff $pause,
        /**
         * How long a trial holds a half-open breaker before another request may go as the trial,
         * in milliseconds. A trial whose answer never comes, because its process ended or its
         * outcome was never kept, holds it no longer. None is taken as a millisecond, so a trial
         * always holds it for a while.
         */
        public int $trial,
    ) {
        if ($failures < 0 || $failures > Backoff::MOST_FAILURES) {
            throw new ValueError("the failures that open a breaker are a count from 0 to 4294967295, not {$failures}");
        }
        Waits::check($trial, 'a trial');
    }

    /**
     * Five failures in a row, a pause of half a minute doubling to half an hour, jittered, and a
     * minute for a trial.
     *
     * Five, because a service that fails five different requests in a row is down rather than
     * unlucky; half a minute, because a restart is over by then; half an hour, because a service
     * down longer is the caller's to look into rather than to keep asking; jittered, because
     * processes that each keep a breaker of their own opened theirs at the same moment; and a
     * minute, longer than a request is let take.
     */
    public static function standard(): self
    {
        return new self(5, new Backoff(30_000, 1_800_000, true), 60_000);
    }

    /** The longest pause, in milliseconds: the pause's longest, or its first where that is longer. */
    public function longest(): int
    {
        return max($this->pause->longest, $this->pause->first);
    }
}

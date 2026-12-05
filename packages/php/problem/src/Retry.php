<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

/**
 * How often to try, and how long to wait in between, before a failure is reported.
 *
 * A service that is still starting, or a connection reset while its host restarts, fails once
 * and works on the next breath. Reporting that teaches a reader that the tool cries wolf. So a
 * failure that might be a blip is tried again, and only what survives is reported, with how
 * many times it was tried.
 *
 * Nothing here waits. The caller does, through whatever timer it has.
 */
final readonly class Retry
{
    public function __construct(
        /** How many times to try in total, the first included. */
        public int $attempts = 3,
        /**
         * How long the first retry waits, in milliseconds. Each one after it waits that much
         * longer than the one before: linear, and derived from the attempt, so the waits and
         * the attempts cannot drift apart.
         */
        public int $wait = 200,
    ) {}

    /**
     * How long to wait before trying again, in milliseconds, where `attempt` is how many have
     * been made. Null once the attempts are spent, when the failure is the answer, and before
     * the first has been made.
     */
    public function again(int $attempt): ?int
    {
        if ($attempt < 1 || $attempt >= $this->attempts) {
            return null;
        }

        return $this->wait > intdiv(PHP_INT_MAX, $attempt) ? PHP_INT_MAX : $this->wait * $attempt;
    }

    /**
     * How a failure that survived `attempts` reads, so every surface says it the same way.
     *
     * Null where it gave up before the attempts were spent, or was only ever tried once:
     * claiming persistence for something nobody tried again overstates it.
     */
    public function said(int $attempts): ?string
    {
        return $attempts >= max($this->attempts, 2) ? "still failing after {$attempts} attempts" : null;
    }
}

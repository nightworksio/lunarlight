<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use Lunarlight\Backoff\Backoff;
use ValueError;

/**
 * How often to try, and how long to wait in between, before a failure is reported.
 *
 * A service that is still starting, or a connection reset while its host restarts, fails once
 * and works on the next breath. Reporting that teaches a reader that the tool cries wolf. So a
 * failure that might be a blip is tried again, and only what survives is reported, with how
 * many times it was tried.
 *
 * Each retry waits twice as long as the one before, as `lunarlight-backoff` works a wait out, so a
 * service that is down is asked less and less often. Nothing here waits. The caller does,
 * through whatever timer it has.
 */
final readonly class Retry
{
    /** How long the first retry waits by default, in milliseconds. */
    public const int FIRST = 200;

    /**
     * How long each retry waits: the first {@see Retry::FIRST} where none is given, doubled for
     * each after it, unspread and held to the longest wait a {@see Backoff} counts. The waits are
     * worked out by the attempt, so they and the attempts cannot drift apart.
     */
    public Backoff $backoff;

    public function __construct(
        /** How many times to try in total, the first included. */
        public int $attempts = 3,
        ?Backoff $backoff = null,
    ) {
        $this->backoff = $backoff ?? new Backoff(self::FIRST, Backoff::MOST, false);
    }

    /**
     * How long to wait before trying again, in milliseconds, where `attempt` is how many have
     * been made: the backoff's wait after `attempt` failures in a row, moved by `draw` where it
     * is jittered. Null once the attempts are spent, when the failure is the answer, and before
     * the first has been made.
     *
     * @throws ValueError where `draw` is not from 0 to 65,535
     */
    public function again(int $attempt, ?int $draw = null): ?int
    {
        if ($attempt < 1 || $attempt >= $this->attempts) {
            return null;
        }

        return $this->backoff->wait(min($attempt - 1, Backoff::MOST_FAILURES), $draw);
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

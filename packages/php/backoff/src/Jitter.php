<?php

declare(strict_types=1);

namespace Lunarlight\Backoff;

use Lunarlight\Backoff\Internal\Waits;
use ValueError;

/**
 * How far, as a share of it, a wait is moved at random, shorter or longer: a tenth moves a wait of
 * a second to anywhere from 900 to 1,100 milliseconds.
 *
 * Many clients that failed at the same moment, because the service they share went down, would
 * otherwise all ask again at the same moment, and again after the same doubled wait, each time all
 * at once. Moved apart at random, they reach the service spread out as it comes back.
 *
 * It is for a wait the client chose. One the service named, in `Retry-After` or anywhere else, is
 * best waited as it is: shorter would ask before the service said to, and the service has already
 * spread its clients as it chose.
 *
 * The move is worked out in whole milliseconds from a draw of 16 bits, so every language moves a
 * wait alike for the same draw:
 *
 *     spread = wait × percent ÷ 100, rounded down
 *     moved  = wait − spread + (2 × spread × draw) ÷ 65,536, rounded down
 *
 * The moved wait is at least `wait − spread` and less than `wait + spread`, and on average `wait`.
 */
final readonly class Jitter
{
    private function __construct(private int $percent) {}

    /**
     * A tenth of the wait either way: enough to spread clients that failed together, and too
     * little to change how long a run waits in all.
     */
    public static function tenth(): self
    {
        return new self(10);
    }

    /**
     * `percent` of the wait either way, where that is from none to all of it: a wait is never
     * moved to below nothing. Null otherwise.
     */
    public static function percent(int $percent): ?self
    {
        return $percent >= 0 && $percent <= 100 ? new self($percent) : null;
    }

    /** The share of the wait it moves it by, in percent. */
    public function get(): int
    {
        return $this->percent;
    }

    /**
     * `wait` milliseconds, moved as `draw` says, and held to {@see Backoff::MOST}.
     *
     * @throws ValueError where `wait` is below 0 or above {@see Backoff::MOST}, or `draw` is not
     *                    from 0 to 65,535
     */
    public function spread(int $wait, int $draw): int
    {
        Waits::check($wait, 'the wait');
        Waits::draw($draw);
        // Each product is worked out in parts that stay within 64 bits: the hundreds and what is
        // left of them, and the multiples of 32,768 and what is left of those.
        $spread = intdiv($wait, 100) * $this->percent + intdiv($wait % 100 * $this->percent, 100);
        $within = ($spread >> 15) * $draw + (($spread & 0x7FFF) * $draw >> 15);

        return min($wait - $spread + $within, Backoff::MOST);
    }
}

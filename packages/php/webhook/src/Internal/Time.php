<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Internal;

use DateTimeInterface;
use SensitiveParameter;

/**
 * The signed time, and how far it may be from now.
 *
 * @internal
 */
final readonly class Time
{
    /** How many seconds it may differ, where the vendor documents no other number. */
    public const int FIVE_MINUTES = 300;

    /** The last second there is a date for: the end of the year 9999, wherever one is. */
    private const int LAST = 253_402_207_200;

    public function __construct(
        /** The header it is in, or nothing where the signature's own holds it. */
        #[SensitiveParameter]
        public ?string $header = null,
        /** In seconds, to either side. */
        public int $tolerance = self::FIVE_MINUTES,
        /** How many of what it counts are in a second. */
        public int $perSecond = 1,
    ) {}

    /**
     * The whole seconds of `now`, or of this moment where there is none. The part of a second is
     * dropped, as the Rust crate drops it, so half a second before 1970 is second 0 and not the
     * second before it, which is where PHP's own `getTimestamp()` rounds to.
     */
    public static function seconds(?DateTimeInterface $now): int
    {
        if ($now === null) {
            return time();
        }
        $seconds = $now->getTimestamp();

        return $seconds < 0 && (int) $now->format('u') > 0 ? $seconds + 1 : $seconds;
    }

    /**
     * The moment `written` counts to, in digits alone: a sign or a space is read by some parsers and
     * not by others.
     */
    public function moment(#[SensitiveParameter] string $written): ?Moment
    {
        // A number too large for PHP reads as the largest there is.
        $count = preg_match('/^[0-9]+$/D', $written) === 1 ? (int) $written : PHP_INT_MAX;

        return intdiv($count, $this->perSecond) > self::LAST
            ? null
            : new Moment($count * intdiv(Moment::SECOND, $this->perSecond), $this->tolerance * Moment::SECOND);
    }
}

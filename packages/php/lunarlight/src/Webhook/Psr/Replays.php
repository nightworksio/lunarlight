<?php

declare(strict_types=1);

namespace Lunarlight\Webhook\Psr;

use DateTimeImmutable;
use Lunarlight\Webhook\Refused;
use Lunarlight\Webhook\Seen;
use Lunarlight\Webhook\Verified;
use ValueError;

/**
 * What {@see VerifyWebhook} does with a delivery that comes a second time.
 *
 * Whoever saw a delivery can send it again, and it verifies again: for as long as its key is used,
 * where its vendor signs no time. So the middleware asks for one of these by name, and is never made
 * without the question answered.
 */
final readonly class Replays
{
    /** How long a delivery is remembered where no time is given: a week, in seconds. */
    public const int WEEK = 604_800;

    private function __construct(private ?Seen $seen = null, private int $seconds = self::WEEK)
    {
    }

    /**
     * A delivery `seen` was told of is refused.
     *
     * Each is remembered for `seconds`, and never for less long than the time its vendor signed is
     * accepted. Where no time is signed, one captured is refused for exactly that long.
     *
     * A delivery that names no id is refused too, as nothing tells it from another: that is every one
     * of a scheme whose vendor presents a token and signs nothing, which takes {@see accepted()}.
     *
     * @throws ValueError where `seconds` is less than one, which would remember nothing
     */
    public static function refused(Seen $seen, int $seconds = self::WEEK): self
    {
        if ($seconds < 1) {
            throw new ValueError('a delivery is remembered for one second or more');
        }

        return new self($seen, $seconds);
    }

    /**
     * A delivery that comes again is handled again, so whoever captured one can have it handled as
     * often as they like. It is for a handler that does the same however often it is asked, and for a
     * vendor that signs nothing.
     */
    public static function accepted(): self
    {
        return new self();
    }

    /**
     * The delivery, remembered where replays are refused.
     *
     * @throws Refused where it came before, names no id, or the store threw
     */
    public function once(Verified $verified): Verified
    {
        return $this->seen === null
            ? $verified
            : $verified->once($this->seen, new DateTimeImmutable("+{$this->seconds} seconds"));
    }

    /**
     * Forgets a delivery whose handling failed, so its sender's next attempt is accepted.
     *
     * @throws Refused where the store threw
     */
    public function release(Verified $verified): void
    {
        if ($this->seen !== null) {
            $verified->release($this->seen);
        }
    }
}

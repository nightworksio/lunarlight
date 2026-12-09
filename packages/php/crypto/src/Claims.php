<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use DateTimeInterface;

/**
 * What a VAPID token says (RFC 8292, section 2): the push service it is for, when it stops being
 * good, and whom to contact.
 */
final readonly class Claims
{
    private function __construct(
        /** The push service's origin, the `aud`. */
        public string $audience,
        /** When the token stops being good, in seconds since 1970, the `exp`. */
        public int $expires,
        /** Whom to contact, the `sub`. */
        public Subject $subject,
    ) {}

    /**
     * The claims of a token for the push service at `audience` that lasts `lifetime` seconds from
     * `now`, the time the caller's clock gives, counted in whole seconds.
     *
     * A push service refuses a token whose `aud` is not the origin of the endpoint it was sent to,
     * so it is `https://` and a host, with a port where the endpoint names one, and nothing after;
     * and one that lasts longer than a day, so it lasts {@see Vapid::LIFETIME} by default and
     * {@see Vapid::MOST_LIFETIME} at most.
     *
     * @throws VapidError as `audience` where the audience is not an origin of at most
     *                    {@see Vapid::MOST_AUDIENCE_BYTES} bytes, and as `lifetime` where the
     *                    token would last less than a second or longer than a day
     */
    public static function of(
        string $audience,
        Subject $subject,
        DateTimeInterface $now,
        int $lifetime = Vapid::LIFETIME,
    ): self {
        $host = str_starts_with($audience, Vapid::HTTPS)
            ? Vapid::host(substr($audience, \strlen(Vapid::HTTPS)))
            : null;
        $origin = $host !== null && \strlen($host) + \strlen(Vapid::HTTPS) === \strlen($audience);
        if (\strlen($audience) > Vapid::MOST_AUDIENCE_BYTES || !Vapid::unencoded($audience) || !$origin) {
            throw new VapidError(VapidReason::Audience);
        }
        if ($lifetime < 1 || $lifetime > Vapid::MOST_LIFETIME) {
            throw new VapidError(VapidReason::Lifetime);
        }

        // The seconds since 1970 are rounded down, before 1970 as after.
        return new self($audience, $now->getTimestamp() + $lifetime, $subject);
    }

    /**
     * @internal The claims as the token's payload: `aud`, `exp` and `sub`, in that order and
     * without spaces. Neither text holds a character JSON escapes, so each is written as it is.
     */
    public function payload(): string
    {
        return "{\"aud\":\"{$this->audience}\",\"exp\":{$this->expires},\"sub\":\"{$this->subject->text}\"}";
    }
}

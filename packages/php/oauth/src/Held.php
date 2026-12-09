<?php

declare(strict_types=1);

namespace Lunarlight\OAuth;

use DateTimeImmutable;
use InvalidArgumentException;
use LogicException;
use Lunarlight\Clock\Clock;
use Lunarlight\Secret\Secret;
use SensitiveParameter;

/**
 * The access token the last request gave, and the instant it is let go at.
 *
 * A token is asked for once and sent until a margin before it ends, so a request that is slow to
 * arrive, or a clock that is a little behind the service's, never sends one that has ended. One
 * that lasts no longer than the margin, or whose end was not said, is sent once and not held. The
 * time is read through a {@see Clock}, so a test moves it as it likes.
 *
 * It is held in memory alone, and a dump shows it as its redaction.
 */
final class Held
{
    /** How long before its end a token is no longer sent, by default, in seconds. */
    public const int MARGIN = 300;

    /**
     * The longest a token is held, by default, in seconds, whatever it says it lasts: an hour, as
     * long as most services let one last, so a lifetime a service wrote wrongly is not trusted for
     * long.
     */
    public const int LONGEST = 3600;

    /** The last microsecond Rust's timestamps hold, late in the year 9999: a token is held up to it. */
    private const int LAST = 253_402_207_200_999_999;

    private ?Secret $token = null;

    /** The microsecond since 1970 it is let go at. */
    private int $until = 0;

    /**
     * Nothing held, letting a token go `margin` seconds before its end, and holding it for at most
     * `longest` seconds from when it is kept.
     *
     * @throws InvalidArgumentException where either is negative
     */
    public function __construct(
        private readonly int $margin = self::MARGIN,
        private readonly int $longest = self::LONGEST,
    ) {
        if ($margin < 0 || $longest < 0) {
            throw new InvalidArgumentException('a margin and a longest time are not negative');
        }
    }

    /** The access token it holds at the clock's now, where it holds one still to be sent. */
    public function current(Clock $clock): ?Secret
    {
        return $this->token !== null && self::microseconds($clock->now()) < $this->until ? $this->token : null;
    }

    /**
     * It, holding `token`'s access token from the clock's now until its margin before its end; or
     * holding nothing, where it lasts no longer than the margin or did not say. Whether it is held.
     */
    public function keep(Token $token, Clock $clock): bool
    {
        $left = $token->expiresIn === null ? 0 : min($token->expiresIn, $this->longest) - $this->margin;
        $now = self::microseconds($clock->now());
        $held = $left > 0 && $left <= intdiv(self::LAST - $now, 1_000_000);
        $this->token = $held ? $token->accessToken : null;
        $this->until = $held ? $now + $left * 1_000_000 : 0;

        return $held;
    }

    /** It, holding nothing: for a token the service refused before its end, which is asked for again. */
    public function forget(): void
    {
        $this->token = null;
    }

    /** @return array{margin: int, longest: int, token: ?Secret} */
    public function __debugInfo(): array
    {
        return ['margin' => $this->margin, 'longest' => $this->longest, 'token' => $this->token];
    }

    /** @return never */
    public function __serialize(): array
    {
        throw new LogicException('a held token is not serialised: keep the token where it has to be kept');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a held token is not unserialised: make it with new Held');
    }

    private static function microseconds(DateTimeImmutable $at): int
    {
        return $at->getTimestamp() * 1_000_000 + (int) $at->format('u');
    }
}

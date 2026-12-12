<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

use InvalidArgumentException;
use Lunarlight\Http\Headers;
use SensitiveParameter;

/**
 * What a stream leaves for the connection after it: the last event id it dispatched that a
 * `Last-Event-ID` header can carry, and the reconnection time it asked for.
 *
 * The standard keeps both on the event source rather than on one connection, so a server that
 * resumes from an id is handed the id the client last saw however many times the connection
 * dropped. A {@see Parser} keeps one up to date, and a parser made with it starts the next
 * connection from it.
 *
 * An id is sent back as a header, and http holds every header's value to one rule, as the Rust
 * crate's `Reconnect` says: a stream may set an id the rule refuses, and its events carry it as the
 * standard says, but the reconnection keeps the last id before it that the header can carry, so a
 * stream cannot stop its reader from reconnecting with any id at all.
 */
final readonly class Reconnect
{
    /** The header a reconnection sends the last event id in. */
    public const string HEADER = 'Last-Event-ID';

    /**
     * The longest `retry` taken, in milliseconds: 2^53 − 1, the largest integer every language
     * holds exactly, so a reader in each answers the same. It is some 285,000 years; a longer one
     * is ignored, as one that is not digits is.
     */
    public const int MOST_RETRY = 9_007_199_254_740_991;

    /**
     * The id kept and the wait asked for: no id and no wait for a first connection.
     *
     * @throws SseError {@see Reason::IdBreaksLine} or {@see Reason::IdHoldsNull} where the id holds
     *                  what no stream can set one to, since sent as a header a line break would end
     *                  it and start another; {@see Reason::IdUnsendable} where it holds anything
     *                  else a `Last-Event-ID` header cannot carry; {@see Reason::RetryTooLong} where
     *                  the wait is longer than {@see self::MOST_RETRY}, which no stream can ask for
     * @throws InvalidArgumentException where the wait is negative
     */
    public function __construct(
        #[SensitiveParameter]
        private string $lastEventId = '',
        /** The reconnection time the stream asked for, in milliseconds, or null where it asked for none. */
        private ?int $retry = null,
    ) {
        if (strpbrk($lastEventId, "\r\n") !== false) {
            throw new SseError(Reason::IdBreaksLine);
        }
        if (str_contains($lastEventId, "\0")) {
            throw new SseError(Reason::IdHoldsNull);
        }
        if (!self::carried($lastEventId)) {
            throw new SseError(Reason::IdUnsendable);
        }
        self::milliseconds($retry);
    }

    /**
     * Resuming from an id the caller kept, as from a store across a restart, with no wait asked for.
     *
     * @throws SseError as the constructor does
     */
    public static function resuming(#[SensitiveParameter] string $lastEventId): self
    {
        return new self($lastEventId);
    }

    /**
     * The same state, with the wait a stream asked for before, in milliseconds, as the caller kept it.
     *
     * @throws SseError {@see Reason::RetryTooLong} where it is longer than {@see self::MOST_RETRY}
     * @throws InvalidArgumentException where it is negative
     */
    public function withRetry(int $milliseconds): self
    {
        return new self($this->lastEventId, $milliseconds);
    }

    /**
     * The last event id the stream dispatched that a `Last-Event-ID` header can carry, or null where
     * it set none or set it to nothing.
     */
    public function lastEventId(): ?string
    {
        return $this->lastEventId === '' ? null : $this->lastEventId;
    }

    /**
     * The `Last-Event-ID` header a reconnection sends, or null where there is no id to send: the
     * standard sends the header only with one.
     *
     * @return ?array{string, string} its name and its value
     */
    public function header(): ?array
    {
        return $this->lastEventId === '' ? null : [self::HEADER, $this->lastEventId];
    }

    /** The reconnection time the stream asked for with `retry`, in milliseconds, where it asked for one. */
    public function retry(): ?int
    {
        return $this->retry;
    }

    /**
     * How long to wait before reconnecting, in milliseconds: what the stream asked for, or
     * `otherwise`, the caller's own, where it asked for nothing. The standard leaves the first
     * value to the client, and lets it wait longer, as a backoff after failures does.
     */
    public function wait(int $otherwise): int
    {
        return $this->retry ?? $otherwise;
    }

    /**
     * Whether `id` can be sent back as the value of a `Last-Event-ID` header.
     *
     * @internal
     */
    public static function carried(#[SensitiveParameter] string $id): bool
    {
        return Headers::unwritable(self::HEADER, $id) === null;
    }

    /**
     * `wait` as a reader takes it, where it is one.
     *
     * @throws SseError
     * @throws InvalidArgumentException
     *
     * @internal
     */
    public static function milliseconds(?int $wait): void
    {
        if ($wait !== null && $wait < 0) {
            throw new InvalidArgumentException('a wait is not negative');
        }
        if ($wait !== null && $wait > self::MOST_RETRY) {
            throw new SseError(Reason::RetryTooLong);
        }
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Http;

/**
 * How far a request got before it went unanswered, by the name it has in every language, as the
 * Rust crate's `UnansweredKind` says it. What tells the four apart is what may be done next.
 */
enum Unanswered: string
{
    /** It was not sent, because it may not reach the host its URL names. */
    case Refused = 'refused';
    /** No connection to the host was made, so nothing of the request left. */
    case Unconnected = 'unconnected';
    /** The connection broke off before an answer was read. */
    case Broken = 'broken';
    /** The host took the connection and did not answer in time. */
    case TimedOut = 'timed_out';

    /** What happened to the request, as the end of a sentence. */
    public function says(): string
    {
        return match ($this) {
            self::Refused => 'may not be reached',
            self::Unconnected => 'could not be reached',
            self::Broken => 'broke off before it answered',
            self::TimedOut => 'did not answer in time',
        };
    }

    /** Whether the request provably never left, so one that must not be made twice may be made again. */
    public function unsent(): bool
    {
        return $this === self::Refused || $this === self::Unconnected;
    }

    /**
     * Whether a connection was made before it failed: asking again costs the whole wait again, and
     * the request may have been acted on, so only a connection never made is worth trying again at
     * once.
     */
    public function connected(): bool
    {
        return $this === self::Broken || $this === self::TimedOut;
    }
}

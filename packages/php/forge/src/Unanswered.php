<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

/**
 * Why nothing answered a request, as the caller's client tells it, by the name it has in every
 * language.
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
}

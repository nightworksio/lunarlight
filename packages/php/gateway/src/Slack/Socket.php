<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Slack;

/**
 * One connection a session opened.
 *
 * @internal
 */
final class Socket
{
    public function __construct(
        public readonly int $link,
        /** Until when the session waits for Slack's greeting, in microseconds, or null once Slack greeted it. */
        public ?int $greeting,
        /**
         * When the session asks for the connection that is to take over from it, where Slack said
         * how long it lasts.
         */
        public ?int $renew = null,
    ) {}
}

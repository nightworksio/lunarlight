<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

use ValueError;

/**
 * The most a session reads of one frame it receives: how many bytes, and how deep.
 *
 * By default 4 MiB, nested 128 deep. Discord's largest dispatch is the guild a bot is in, with its
 * channels, roles and members, which runs to a few hundred kilobytes for a large community and past
 * a megabyte only for the largest; Slack's envelopes are smaller still. 128 is the depth most JSON
 * readers stop at, so whatever reads a dispatch's data next reads it too. A caller that holds a
 * connection to a larger guild raises it.
 */
final readonly class Limits
{
    /**
     * At most `bytes` bytes, in UTF-8, at most `depth` arrays and objects inside each other.
     *
     * @throws ValueError where either is below 0
     */
    public function __construct(
        public int $bytes = 4 * 1024 * 1024,
        public int $depth = 128,
    ) {
        if ($bytes < 0 || $depth < 0) {
            throw new ValueError("a limit is a count, not {$bytes} or {$depth}");
        }
    }
}

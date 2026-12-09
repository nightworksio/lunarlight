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
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /**
     * At most `bytes` bytes, in UTF-8, at most `depth` arrays and objects inside each other.
     *
     * @throws ValueError where either is below 0
     */
    public function __construct(
        private int $bytes = 4 * 1024 * 1024,
        private int $depth = 128,
    ) {
        if ($bytes < 0 || $depth < 0) {
            throw new ValueError("a limit is a count, not {$bytes} or {$depth}");
        }
    }

    /**
     * The same limits, reading at most `bytes` bytes of a frame, in UTF-8.
     *
     * @throws ValueError where it is below 0
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->depth);
    }

    /**
     * The same limits, reading at most `depth` arrays and objects inside each other.
     *
     * @throws ValueError where it is below 0
     */
    public function depth(int $depth): self
    {
        return new self($this->bytes, $depth);
    }

    /** The most bytes of a frame read, in UTF-8. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most arrays and objects inside each other read. */
    public function mostDepth(): int
    {
        return $this->depth;
    }
}

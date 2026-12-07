<?php

declare(strict_types=1);

namespace Lunarlight\Sse;

use InvalidArgumentException;

/**
 * What a {@see Parser} holds at most, in bytes of the stream: one line, its end not counted; one
 * event's data, its lines joined with `\n`; and what it holds at once, which is the line being read
 * and the data and name of the event being gathered.
 *
 * Sixteen MiB for a line and for an event, and thirty-two held at once, as in Rust: an event of
 * megabytes arrives, and a stream that never ends a line is refused long before it fills the
 * memory of a small host.
 */
final readonly class Limits
{
    public const int SIXTEEN_MIB = 16 * 1024 * 1024;

    /** @throws InvalidArgumentException where any is negative */
    public function __construct(
        public int $line = self::SIXTEEN_MIB,
        public int $event = self::SIXTEEN_MIB,
        public int $held = 2 * self::SIXTEEN_MIB,
    ) {
        if ($line < 0 || $event < 0 || $held < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }
}

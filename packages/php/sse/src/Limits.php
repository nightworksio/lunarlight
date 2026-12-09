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
 * memory of a small host. `new Limits()` gives those, and each method that sets a bound answers
 * new limits.
 */
final readonly class Limits
{
    public const int SIXTEEN_MIB = 16 * 1024 * 1024;

    /** @throws InvalidArgumentException where any is negative */
    public function __construct(
        private int $line = self::SIXTEEN_MIB,
        private int $event = self::SIXTEEN_MIB,
        private int $held = 2 * self::SIXTEEN_MIB,
    ) {
        if ($line < 0 || $event < 0 || $held < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }

    /**
     * The same limits, with at most `line` bytes in one line, its end not counted.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function line(int $line): self
    {
        return new self($line, $this->event, $this->held);
    }

    /**
     * The same limits, with at most `event` bytes of data in one event, its lines joined with `\n`.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function event(int $event): self
    {
        return new self($this->line, $event, $this->held);
    }

    /**
     * The same limits, holding at most `held` bytes at once: the line being read and the data and
     * name of the event being gathered.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function held(int $held): self
    {
        return new self($this->line, $this->event, $held);
    }

    /** The most bytes a line may have. */
    public function mostLine(): int
    {
        return $this->line;
    }

    /** The most bytes an event's data may have. */
    public function mostEvent(): int
    {
        return $this->event;
    }

    /** The most bytes held at once. */
    public function mostHeld(): int
    {
        return $this->held;
    }
}

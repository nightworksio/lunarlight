<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use InvalidArgumentException;

/**
 * The most a reader of a text takes on: how many bytes, and how deep; the Rust crates'
 * `lunarlight_lines::Limits`.
 *
 * What a byte and a level of depth are, and how much is enough, belong to each reader, so the
 * defaults are its own: a reader's `Limits` extends this one with its `BYTES` and `DEPTH`, which
 * `new Limits()` gives, and says there why they are what they are. Each method that sets a bound
 * answers new limits of the reader's own class.
 *
 * @internal
 *
 * @phpstan-consistent-constructor
 */
abstract readonly class Limits
{
    /**
     * At most `bytes` bytes, at most `depth` deep.
     *
     * @throws InvalidArgumentException where either is negative
     */
    public function __construct(private int $bytes, private int $depth)
    {
        Bounds::counts($bytes, $depth);
    }

    /**
     * The same limits, reading at most `bytes` bytes.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): static
    {
        return new static($bytes, $this->depth);
    }

    /**
     * The same limits, reading at most `depth` deep.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function depth(int $depth): static
    {
        return new static($this->bytes, $depth);
    }

    /** The most bytes read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The deepest read. */
    public function mostDepth(): int
    {
        return $this->depth;
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

use InvalidArgumentException;

/**
 * How much of a cassette is read.
 *
 * A cassette is a file a test reads on every run, which someone else may have written, and it is
 * read whole into memory before a byte of it is replayed. So its length is bounded, and checked
 * before it is decoded. A file past the bound is refused whole. By default 16 MiB, as in Rust: a
 * recording of a test's exchanges is some kilobytes, and a file past this was most likely recorded
 * by mistake. What a recorder hands over, and what `toJson` writes, is read back within the
 * default, so every recording reads within it.
 */
final readonly class Limits
{
    /** 16 MiB, the most bytes a file has by default. */
    public const int BYTES = 16 << 20;

    /**
     * Limits of at most `bytes` bytes of a file read.
     *
     * @throws InvalidArgumentException where the bound is negative
     */
    public function __construct(private int $bytes = self::BYTES)
    {
        if ($bytes < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }

    /**
     * The same limits, reading at most `bytes` bytes of a file.
     *
     * @throws InvalidArgumentException where the bound is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes);
    }

    /** The most bytes of a file that are read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }
}

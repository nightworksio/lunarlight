<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use InvalidArgumentException;

/**
 * The most a reader takes on: how many bytes, and how deep; the Rust crate's and the TypeScript
 * package's `Limits`.
 *
 * The bytes bound the text, and they bound what its values say too: a text whose values, each
 * alias counted as the value it names, say more than this many bytes is refused, so no text reads
 * as more than a text of the same limit could write out in full. The depth is the most sequences
 * and mappings within each other, aliases followed: `{}` is one deep, `[{}]` two, and `1` none.
 * Nothing here recurses, so the depth does not guard this package's stack; it is there because the
 * code that takes a value from here may recurse over it.
 *
 * By default a mebibyte, nested 64 deep, as in Rust: a file of settings or a workflow kept by hand
 * is some tens of kilobytes, and nothing written by a person nests 64 deep. `new Limits()` gives
 * those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /** A mebibyte, the most bytes a text has by default. */
    public const int BYTES = 1024 * 1024;

    /** The deepest a text nests by default. */
    public const int DEPTH = 64;

    /** @throws InvalidArgumentException where either is negative */
    public function __construct(private int $bytes = self::BYTES, private int $depth = self::DEPTH)
    {
        if ($bytes < 0 || $depth < 0) {
            throw new InvalidArgumentException("limits are not negative: {$bytes} bytes, {$depth} deep");
        }
    }

    /**
     * The same limits, reading at most `bytes` bytes.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->depth);
    }

    /**
     * The same limits, reading sequences and mappings at most `depth` within each other.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function depth(int $depth): self
    {
        return new self($this->bytes, $depth);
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

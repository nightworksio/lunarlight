<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;

/**
 * How much CBOR is read: its bytes, how deep its maps and arrays nest, and how many items it holds.
 *
 * Each grows with the bytes in its own way: a few kilobytes of empty arrays nest past any stack,
 * and a few kilobytes of one-byte items are many times that once read. So each has a bound of its
 * own, and bytes past one are refused before the rest is read. By default they hold an
 * authenticator's attestation with its certificates many times over, as in Rust.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /** 64 KiB of bytes. */
    public const int MOST_BYTES = 64 * 1024;

    /** 16 levels of maps and arrays, four times the four CTAP2 lets an authenticator write. */
    public const int MOST_DEPTH = 16;

    /** 4096 items, each key and each value of a map one. */
    public const int MOST_ITEMS = 4096;

    /** @throws InvalidArgumentException where a bound is negative */
    public function __construct(
        private int $bytes = self::MOST_BYTES,
        private int $depth = self::MOST_DEPTH,
        private int $items = self::MOST_ITEMS,
    ) {
        Bounds::counts($bytes, $depth, $items);
    }

    /**
     * The same limits, reading at most `bytes` bytes.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->depth, $this->items);
    }

    /**
     * The same limits, reading maps and arrays at most `depth` levels deep: the outermost is the
     * first level, and an item that is neither nests nothing.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function depth(int $depth): self
    {
        return new self($this->bytes, $depth, $this->items);
    }

    /**
     * The same limits, reading at most `items` items, the outermost among them, and each key and
     * each value of a map one.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function items(int $items): self
    {
        return new self($this->bytes, $this->depth, $items);
    }

    /** The most bytes read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The deepest maps and arrays are read. */
    public function mostDepth(): int
    {
        return $this->depth;
    }

    /** The most items read. */
    public function mostItems(): int
    {
        return $this->items;
    }
}

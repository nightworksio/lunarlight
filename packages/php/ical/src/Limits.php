<?php

declare(strict_types=1);

namespace Lunarlight\Ical;

use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;

/**
 * How much of a calendar file is read: its bytes, one line once its folds are joined, its
 * components, its properties, its parameter values, and how deep components nest.
 *
 * A cap on a file is a cap on the file, not on what it is read into: a property is a few bytes
 * written and many held, so a file of nothing but short properties, or of one property with
 * thousands of empty parameter values, is many times larger read than written. So each thing
 * that grows with the file has a limit of its own, and a file past one is refused with the limit
 * named, before the rest is read. By default they hold a feed of several years of a busy
 * calendar, as in Rust.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /** 16 MiB of file. */
    public const int MOST_BYTES = 16 * 1024 * 1024;

    /** 256 KiB of one line once its folds are joined, which holds a small attachment written into the file. */
    public const int MOST_LINE_BYTES = 256 * 1024;

    /** 50 000 components, events and their alarms and zones together. */
    public const int MOST_COMPONENTS = 50_000;

    /** 200 000 properties. */
    public const int MOST_PROPERTIES = 200_000;

    /**
     * 1 000 000 parameter values, all the properties' together: an attendee has a dozen at most, and
     * an empty value is one byte written and a string held.
     */
    public const int MOST_PARAMS = 1_000_000;

    /** 8 levels of components, where RFC 5545 has three: a calendar, an event, and its alarm. */
    public const int MOST_DEPTH = 8;

    /** @throws InvalidArgumentException where a bound is negative */
    public function __construct(
        private int $bytes = self::MOST_BYTES,
        private int $lineBytes = self::MOST_LINE_BYTES,
        private int $components = self::MOST_COMPONENTS,
        private int $properties = self::MOST_PROPERTIES,
        private int $params = self::MOST_PARAMS,
        private int $depth = self::MOST_DEPTH,
    ) {
        Bounds::counts($bytes, $lineBytes, $components, $properties, $params, $depth);
    }

    /**
     * The same limits, reading at most `bytes` of a file, its byte order mark and its line ends
     * counted.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->lineBytes, $this->components, $this->properties, $this->params, $this->depth);
    }

    /**
     * The same limits, reading at most `bytes` of one line once its folds are joined, its line end
     * and the space or tab that starts each fold not counted.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function lineBytes(int $bytes): self
    {
        return new self($this->bytes, $bytes, $this->components, $this->properties, $this->params, $this->depth);
    }

    /**
     * The same limits, reading at most `components` components, each calendar among them.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function components(int $components): self
    {
        return new self($this->bytes, $this->lineBytes, $components, $this->properties, $this->params, $this->depth);
    }

    /**
     * The same limits, reading at most `properties` properties, `BEGIN` and `END` not counted.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function properties(int $properties): self
    {
        return new self($this->bytes, $this->lineBytes, $this->components, $properties, $this->params, $this->depth);
    }

    /**
     * The same limits, reading at most `params` parameter values, all the file's properties
     * together.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function params(int $params): self
    {
        return new self($this->bytes, $this->lineBytes, $this->components, $this->properties, $params, $this->depth);
    }

    /**
     * The same limits, reading components at most `depth` deep, a calendar being one.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function depth(int $depth): self
    {
        return new self($this->bytes, $this->lineBytes, $this->components, $this->properties, $this->params, $depth);
    }

    /** The most bytes of a file that are read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most bytes of one line that are read. */
    public function mostLineBytes(): int
    {
        return $this->lineBytes;
    }

    /** The most components that are read. */
    public function mostComponents(): int
    {
        return $this->components;
    }

    /** The most properties that are read. */
    public function mostProperties(): int
    {
        return $this->properties;
    }

    /** The most parameter values that are read. */
    public function mostParams(): int
    {
        return $this->params;
    }

    /** The deepest components that are read. */
    public function mostDepth(): int
    {
        return $this->depth;
    }
}

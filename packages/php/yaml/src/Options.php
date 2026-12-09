<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use InvalidArgumentException;

/**
 * What a text is read within: its {@see Limits}, how many values, and whether a tagged scalar is
 * read; the Rust crate's and the TypeScript package's `Options`.
 *
 * The values are every scalar, sequence, mapping and key, each alias counted as the value it
 * names. By default the default limits and a hundred thousand values, as in Rust. Each method
 * answers new options.
 */
final readonly class Options
{
    /**
     * The most values a text holds by default, each alias counted as the value it names.
     *
     * The densest megabyte without an alias, `[a,a,a,…]`, holds half a million, and no file kept
     * by hand comes near a hundred thousand. A text that passes it is nearly always one whose
     * aliases multiply.
     */
    public const int VALUES = 100_000;

    /** @throws InvalidArgumentException where the values are negative */
    public function __construct(
        public Limits $limits = new Limits(),
        public int $values = self::VALUES,
        /**
         * Whether a tagged scalar is read, off by default: no bound, but what is read. A file of
         * settings may name a value it keeps elsewhere by a tag its own program reads, as
         * `password: !secret db_password` does; with tags taken such a scalar is read as text, kept
         * with its tag as written, which {@see Node::$tag} holds. A tag is not followed, so
         * `!!int 5` is the text `5`, and a tag on a sequence or a mapping is refused still.
         */
        public bool $tags = false,
    ) {
        if ($values < 0) {
            throw new InvalidArgumentException("limits are not negative: {$values} values");
        }
    }

    /** The same options, with `limits` in place of these. */
    public function limits(Limits $limits): self
    {
        return new self($limits, $this->values, $this->tags);
    }

    /**
     * The same options, with at most `values` values, each alias counted as the value it names.
     *
     * This is the bound that refuses a text whose aliases multiply, where ten lines of ten aliases
     * each name ten thousand million values. Such a text is small and shallow, and it is read in
     * the time and the memory its own bytes take, because an alias is read as the value it names
     * and never copied. What it would cost is the walk of whatever takes the value next, and this
     * is what bounds that walk.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function values(int $values): self
    {
        return new self($this->limits, $values, $this->tags);
    }

    /** The same options, reading a tagged scalar where `take` is true. */
    public function tags(bool $take): self
    {
        return new self($this->limits, $this->values, $take);
    }
}

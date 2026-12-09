<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use SensitiveParameter;

/**
 * A number, or a range of them, as CLDR writes a sample: `2~4` is 2, 3 and 4, and `0.0~1.5`
 * every number with one digit after the point between.
 */
final readonly class Sample
{
    /**
     * @param string $first the first number, as CLDR writes it: `1.0` is not `1`
     * @param string $last the last number, which is the first for a sample that is no range
     */
    private function __construct(
        #[SensitiveParameter]
        public string $first,
        #[SensitiveParameter]
        public string $last,
    ) {}

    /**
     * @internal
     *
     * The sample CLDR writes as `entry`.
     */
    public static function written(#[SensitiveParameter] string $entry): self
    {
        [$first, $last] = array_pad(explode('~', $entry, 2), 2, $entry);

        return new self($first, $last);
    }
}

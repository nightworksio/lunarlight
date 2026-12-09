<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/** CLDR's samples of the numbers a plural category is for. */
final readonly class Samples
{
    /**
     * @param list<Sample> $integers whole numbers, at most 8
     * @param bool $moreIntegers whether CLDR has more whole numbers than these
     * @param list<Sample> $decimals numbers with a fraction, at most 8: a category that is for
     *                               whole numbers alone has none, and every ordinal one is
     * @param bool $moreDecimals whether CLDR has more numbers with a fraction than these
     */
    private function __construct(
        #[SensitiveParameter]
        public array $integers,
        public bool $moreIntegers,
        #[SensitiveParameter]
        public array $decimals,
        public bool $moreDecimals,
    ) {}

    /**
     * @internal
     *
     * The samples whose entries CLDR writes as these: a number, or a range `first~last`.
     *
     * @param list<string> $integers
     * @param list<string> $decimals
     */
    public static function written(
        #[SensitiveParameter]
        array $integers,
        bool $moreIntegers,
        #[SensitiveParameter]
        array $decimals,
        bool $moreDecimals,
    ): self {
        return new self(
            Lists::map(Sample::written(...), $integers),
            $moreIntegers,
            Lists::map(Sample::written(...), $decimals),
            $moreDecimals,
        );
    }
}

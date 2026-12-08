<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * One of several patterns, by the value of something. In MF2 it is the whole message.
 *
 * @internal
 */
final readonly class Select
{
    /**
     * @param list<Expression> $selectors
     * @param list<Variant> $variants
     */
    public function __construct(
        #[SensitiveParameter]
        public array $selectors,
        #[SensitiveParameter]
        public array $variants,
        public int $start,
        public int $end,
    ) {}
}

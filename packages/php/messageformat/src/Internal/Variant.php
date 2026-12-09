<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A pattern, and the values it is for.
 *
 * @internal
 */
final readonly class Variant
{
    /**
     * @param list<?string> $keys one for each selector: the value it is for, or nothing for
     *                            every value (`*`, or the `other` of MF1)
     * @param list<Text|Expression|Markup|Select> $pattern
     */
    public function __construct(
        #[SensitiveParameter]
        public array $keys,
        #[SensitiveParameter]
        public array $pattern,
        public int $start,
        public int $end,
    ) {}
}

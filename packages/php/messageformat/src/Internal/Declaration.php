<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

/**
 * A variable that is given a meaning: `.input` and `.local`. An `.input` is about the value
 * of its own name.
 *
 * @internal
 */
final readonly class Declaration
{
    public function __construct(
        public string $name,
        public Expression $value,
        public bool $input,
        public int $start,
        public int $end,
    ) {}
}

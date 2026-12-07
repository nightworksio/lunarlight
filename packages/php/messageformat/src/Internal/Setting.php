<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

/**
 * An option of a function or of a markup.
 *
 * @internal
 */
final readonly class Setting
{
    public function __construct(public string $name, public Operand $value, public int $start, public int $end) {}
}

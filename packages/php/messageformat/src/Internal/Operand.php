<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A value: text that is written in the message, or a variable, without its `$`.
 *
 * @internal
 */
final readonly class Operand
{
    public function __construct(#[SensitiveParameter] public string $value, public bool $variable) {}
}

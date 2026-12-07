<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * Something said for people and tools, such as `@translate=no`, which changes nothing.
 *
 * @internal
 */
final readonly class Attribute
{
    public function __construct(public string $name, #[SensitiveParameter] public ?string $value) {}
}

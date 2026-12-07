<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * What is done to a value: a function, by its name without its `:`, and how.
 *
 * @internal
 */
final readonly class Annotation
{
    /** @param list<Setting> $options */
    public function __construct(public string $name, #[SensitiveParameter] public array $options) {}
}

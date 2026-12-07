<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * Text, as it is, without what its syntax makes one write around it.
 *
 * @internal
 */
final readonly class Text
{
    public function __construct(#[SensitiveParameter] public string $text, public int $start, public int $end) {}
}

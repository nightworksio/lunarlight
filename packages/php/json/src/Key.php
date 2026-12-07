<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;

/** The key of a member: what it says, and the bytes it stands at, its quotes included. */
final readonly class Key
{
    /** @param array{int, int} $span */
    public function __construct(#[SensitiveParameter] public string $name, #[SensitiveParameter] public array $span) {}
}

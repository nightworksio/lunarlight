<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;

/**
 * A number, as it is written: `3600`, `3.5` and `1e3` say different things to a reader that
 * wants a whole number, and a float would lose the difference.
 */
final readonly class JsonNumber
{
    public function __construct(#[SensitiveParameter] public string $written) {}

    /** The number as it is written. */
    public function written(): string
    {
        return $this->written;
    }

    /** @return array{} nothing: what it is is its class, and what it says is not shown */
    public function __debugInfo(): array
    {
        return [];
    }
}

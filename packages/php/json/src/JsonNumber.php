<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A number, as it is written: `3600`, `3.5` and `1e3` say different things to a reader that
 * wants a whole number, and a float would lose the difference.
 *
 * It is held in a `SensitiveParameterValue` and read through {@see JsonNumber::written()}, so
 * neither `var_export`, a cast to an array nor `json_encode` reads it, and a number is not
 * serialised: a number may be a credential, as a one-time code is.
 */
final readonly class JsonNumber
{
    /** The number as it is written, out of every dump's reach. */
    private SensitiveParameterValue $written;

    public function __construct(#[SensitiveParameter] string $written)
    {
        $this->written = new SensitiveParameterValue($written);
    }

    /** The number as it is written. */
    public function written(): string
    {
        /** @var string */
        return $this->written->getValue();
    }

    /** @return array{} nothing: what it is is its class, and what it says is not shown */
    public function __debugInfo(): array
    {
        return [];
    }
}

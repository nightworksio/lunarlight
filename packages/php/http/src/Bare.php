<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * One bare item of a structured field (RFC 9651): a value without its parameters.
 *
 * `kind` is `integer`, `decimal`, `string`, `token`, `bytes`, `boolean`, `date` or `display`. A
 * decimal is held in thousandths, so that it is exact; a date is the seconds since 1970 began; a
 * byte sequence is the bytes. A dump shows the kind alone: a value may be a credential, so it is
 * held in a `SensitiveParameterValue` and read through {@see Bare::value()}, where neither
 * `var_export`, a cast to an array nor `json_encode` reads it, and an item is not serialised.
 */
final readonly class Bare
{
    /** The value, out of every dump's reach. */
    private SensitiveParameterValue $value;

    public function __construct(
        public string $kind,
        #[SensitiveParameter]
        int|string|bool $value,
    ) {
        $this->value = new SensitiveParameterValue($value);
    }

    /** The value: a number, a text or the bytes, or a truth, as its kind says. */
    public function value(): int|string|bool
    {
        /** @var int|string|bool */
        return $this->value->getValue();
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind];
    }
}

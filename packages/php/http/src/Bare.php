<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * One bare item of a structured field (RFC 9651): a value without its parameters.
 *
 * `kind` is `integer`, `decimal`, `string`, `token`, `bytes`, `boolean`, `date` or `display`. A
 * decimal is held in thousandths, so that it is exact; a date is the seconds since 1970 began; a
 * byte sequence is the bytes. A dump shows the kind alone: a value may be a credential.
 */
final readonly class Bare
{
    public function __construct(
        public string $kind,
        #[SensitiveParameter]
        public int|string|bool $value,
    ) {}

    /** The value: a number, a text or the bytes, or a truth, as its kind says. */
    public function value(): int|string|bool
    {
        return $this->value;
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind];
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use SensitiveParameter;

/**
 * A number of JSON, as it is written: a lifetime of `3600`, `3.5` and `1e3` are three answers,
 * of which one is a whole number of seconds.
 *
 * @internal
 */
final readonly class JsonNumber
{
    public function __construct(#[SensitiveParameter] public string $written) {}
}

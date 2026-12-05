<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * What tells of a header in JSON and changes nothing else: the leak gate's reading of a body
 * such as `{"name": "Cookie", "value": "…"}`.
 *
 * @internal
 */
final class Told implements Rewrite
{
    public function text(#[SensitiveParameter] string $text): string
    {
        return $text;
    }

    public function takes(string $name, #[SensitiveParameter] string $raw): bool
    {
        return false;
    }

    public function announces(string $name): bool
    {
        return Credentials::carries($name);
    }
}

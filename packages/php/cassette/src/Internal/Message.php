<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * How a rewrite reads what is not a body.
 *
 * @internal
 */
interface Message extends Rewrite
{
    /** A URL or the value of a header, which may have named markers in it. */
    public function line(#[SensitiveParameter] string $text): string;

    public function header(string $name, #[SensitiveParameter] string $value): string;
}

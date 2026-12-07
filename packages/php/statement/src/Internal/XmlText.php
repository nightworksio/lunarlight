<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * A run of text or a CDATA section, as it says, and the byte where it starts.
 *
 * @internal
 */
final readonly class XmlText
{
    public function __construct(#[SensitiveParameter] public string $said, public int $start) {}
}

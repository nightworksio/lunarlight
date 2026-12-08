<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/** @internal */
final readonly class XmlAttribute
{
    public function __construct(
        #[SensitiveParameter]
        public string $local,
        #[SensitiveParameter]
        public string $value,
    ) {}
}

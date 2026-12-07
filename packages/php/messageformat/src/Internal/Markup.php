<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * A mark in the text, such as where a link starts.
 *
 * @internal
 */
final readonly class Markup
{
    /**
     * @param string $kind `open`, `close` or `standalone`
     * @param list<Setting> $options
     * @param list<Attribute> $attributes
     */
    public function __construct(
        public string $kind,
        public string $name,
        #[SensitiveParameter]
        public array $options,
        #[SensitiveParameter]
        public array $attributes,
        public int $start,
        public int $end,
    ) {}
}

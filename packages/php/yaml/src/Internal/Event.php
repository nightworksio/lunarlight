<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * An event of the parser, and where it starts.
 *
 * @internal
 */
final readonly class Event
{
    /**
     * @param int $anchor the parser's number for the anchor on the value, or for the one an alias
     *                    names; 0 where there is none
     */
    public function __construct(
        public EventKind $kind,
        public Marker $at,
        public int $anchor = 0,
        public bool $tagged = false,
        #[SensitiveParameter]
        public string $text = '',
        public Style $style = Style::Plain,
    ) {}
}

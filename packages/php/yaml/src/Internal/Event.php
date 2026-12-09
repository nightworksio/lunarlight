<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Style;
use SensitiveParameter;

/**
 * An event of the parser, where it starts and where it ends.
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
        /**
         * Where it ends, for a scalar, an alias, the start of a collection and the end of a flow
         * collection, as the Rust crate's parser says; where it starts, for every other.
         */
        public ?Marker $end = null,
    ) {}

    /** Where it ends: past its last character, or where it starts for an event of no length. */
    public function end(): Marker
    {
        return $this->end ?? $this->at;
    }
}

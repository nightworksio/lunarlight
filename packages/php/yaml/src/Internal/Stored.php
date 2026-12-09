<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use Lunarlight\Yaml\Style;
use SensitiveParameter;

/**
 * A value as a document keeps it: where it starts, and what it is. A sequence or a mapping is
 * known as one when it starts, and what it holds when it ends. An alias is the very value its
 * anchor is on.
 *
 * @internal
 */
final class Stored
{
    /**
     * The value is the scalar, the items of a sequence or the members of a mapping.
     *
     * @param 'null'|'bool'|'integer'|'float'|'string'|'sequence'|'mapping' $kind
     * @param bool|int|float|string|list<Stored>|array<array-key, Member>|null $value
     */
    public function __construct(
        public readonly int $at,
        public string $kind = 'null',
        #[SensitiveParameter]
        public bool|int|float|string|array|null $value = null,
        /** The tag a scalar is written with, as written, where tags are taken. */
        #[SensitiveParameter]
        public ?string $tag = null,
        /** How a text is written. */
        public ?Style $style = null,
        /** Whether a text has an anchor; null for a value that is no text, as its style is. */
        public ?bool $anchored = null,
    ) {}
}

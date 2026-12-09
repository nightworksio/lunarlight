<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * A sequence or a mapping that is open while a path is looked for.
 *
 * @internal
 */
final class Frame
{
    /** Whether the step after `depth` names one of its values. */
    public bool $found = false;

    /** For a mapping, the key whose value is next. */
    public ?string $key = null;

    /** For a sequence, the index of the next item. */
    public int $index = 0;

    /** The column its first key starts at, for a block mapping. */
    public ?int $column = null;

    /**
     * @param int $at where it starts
     * @param ?int $depth how many steps of the path name it, where it is on the path
     * @param ?int $parent the column of the block mapping it is a value of
     * @param int $end where its last value ends
     */
    public function __construct(
        public readonly bool $mapping,
        public readonly bool $flow,
        public readonly int $at,
        public readonly ?int $depth,
        public readonly ?int $parent,
        public int $end,
    ) {}
}

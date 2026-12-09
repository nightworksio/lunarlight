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

    /**
     * @param int $at where it starts
     * @param ?int $depth how many steps of the path name it, where it is on the path
     * @param ?int $column the column its keys start at, for a block mapping
     * @param int $end where its last value ends
     */
    public function __construct(
        public readonly bool $mapping,
        public readonly bool $flow,
        public readonly int $at,
        public readonly ?int $depth,
        public readonly ?int $column,
        public int $end,
    ) {}
}

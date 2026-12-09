<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * A sequence or a mapping that is open while the text is read.
 *
 * @internal
 */
final class Open
{
    /** @var list<Stored> its items, for a sequence */
    public array $items = [];

    /**
     * @var array<array-key, Member> its members so far, for a mapping, in the order they are written
     *                               and each by its key: so a key written twice is found as the text
     *                               is read, and any key asked for later is found at once
     */
    public array $members = [];

    /** Whether a key is next, for a mapping. */
    public bool $keyNext;

    /** The last key: once a key is read, its value is next. */
    public string $key = '';

    /** Where the last key starts. */
    public int $keyAt;

    /** The deepest level reached inside it, counted from the document. */
    public int $deepest;

    /**
     * @param Stored $node the value it is, whose items or members are filled in when it closes
     * @param int $anchor its anchor, or 0 where it has none
     * @param Spread $before what was held before it, so that what it holds is the difference when
     *                       it closes
     */
    public function __construct(
        public readonly Stored $node,
        public readonly int $anchor,
        public readonly Spread $before,
        public readonly bool $sequence,
        int $depth,
    ) {
        $this->keyNext = !$sequence;
        $this->keyAt = $node->at;
        $this->deepest = $depth;
    }
}

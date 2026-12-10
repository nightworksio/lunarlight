<?php

declare(strict_types=1);

namespace Lunarlight\Cbor\Internal;

/**
 * A map or an array the walk is inside of.
 *
 * @internal
 */
final class Open
{
    /** Whether the item read next is a key. */
    public bool $keyNext = true;

    /** The bytes of its last key. */
    public ?string $lastKey = null;

    public function __construct(
        /** Its node. */
        public readonly int $node,
        /** How many items it holds that are still to be read, a key and its value two. */
        public int $left,
        /** Whether it is a map. */
        public readonly bool $map,
    ) {}
}

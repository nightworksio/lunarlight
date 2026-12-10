<?php

declare(strict_types=1);

namespace Lunarlight\Cbor\Internal;

use Lunarlight\Cbor\Integer;
use Lunarlight\Cbor\Shape;
use SensitiveParameter;

/**
 * One item as the walk reads it: what it is and holds, the bytes it is written in, and the node
 * after every node within it.
 *
 * @internal
 */
final class Node
{
    public function __construct(
        public readonly Shape $shape,
        /** The integer, the bytes or the text it is, or the boolean. */
        #[SensitiveParameter]
        public readonly Integer|string|bool|null $value,
        /** How many items it holds, a key and its value two. */
        public readonly int $count,
        /** The first byte of its head. */
        public readonly int $start,
        /** The byte after its last. */
        public int $end,
        /** The index of the node after it and all it holds. */
        public int $next,
    ) {}
}

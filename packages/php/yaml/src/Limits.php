<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use InvalidArgumentException;
use Lunarlight\Bytes\Limits as BytesLimits;

/**
 * The most a reader takes on: how many bytes, and how deep; the Rust crate's and the TypeScript
 * package's `Limits`.
 *
 * The bytes bound the text, and they bound what its values say too: a text whose values, each
 * alias counted as the value it names, say more than this many bytes is refused, so no text reads
 * as more than a text of the same limit could write out in full. The depth is the most sequences
 * and mappings within each other, aliases followed: `{}` is one deep, `[{}]` two, and `1` none.
 * Nothing here recurses, so the depth does not guard this package's stack; it is there because the
 * code that takes a value from here may recurse over it.
 *
 * By default a mebibyte, nested 64 deep, as in Rust: a file of settings or a workflow kept by hand
 * is some tens of kilobytes, and nothing written by a person nests 64 deep. `new Limits()` gives
 * those, and each method that sets a bound answers new limits.
 */
final readonly class Limits extends BytesLimits
{
    /** A mebibyte, the most bytes a text has by default. */
    public const int BYTES = 1024 * 1024;

    /** The deepest a text nests by default. */
    public const int DEPTH = 64;

    /**
     * At most `bytes` bytes, at most `depth` deep.
     *
     * @throws InvalidArgumentException where either is negative
     */
    public function __construct(int $bytes = self::BYTES, int $depth = self::DEPTH)
    {
        parent::__construct($bytes, $depth);
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub;

use InvalidArgumentException;
use Lunarlight\Bytes\Limits as BytesLimits;

/**
 * How much of a document is read: its bytes, and how deep its arrays and objects nest.
 *
 * By default 256 KiB, 32 deep: far past any actor's document, and small enough that a request
 * naming a hostile document costs its reader little. A document is read whole before any of it is
 * used, so the bytes bound the time and the memory a reading takes.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits extends BytesLimits
{
    /** 256 KiB, the most bytes of a document read by default. */
    public const int BYTES = 256 * 1024;

    /** The deepest arrays and objects nest in a document read by default. */
    public const int DEPTH = 32;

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

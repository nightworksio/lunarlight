<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use InvalidArgumentException;
use Lunarlight\Bytes\Limits as BytesLimits;

/**
 * The most a text may be read at: how many bytes, and how many arrays and objects may be open at
 * once. A megabyte and 128, as in Rust: more than a document kept by hand or a service's answer
 * needs, and little enough that a hostile one costs nothing.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits extends BytesLimits
{
    /** A megabyte, the most bytes a text has by default. */
    public const int BYTES = 1024 * 1024;

    /** The most arrays and objects open at once by default. */
    public const int DEPTH = 128;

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

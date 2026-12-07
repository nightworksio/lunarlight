<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use InvalidArgumentException;

/**
 * The most a text may be read at: how many bytes, and how many arrays and objects may be open at
 * once. A megabyte and 128, as in Rust: more than a document kept by hand or a service's answer
 * needs, and little enough that a hostile one costs nothing.
 */
final readonly class Limits
{
    public const int BYTES = 1024 * 1024;

    public const int DEPTH = 128;

    /** @throws InvalidArgumentException where either is negative */
    public function __construct(public int $bytes = self::BYTES, public int $depth = self::DEPTH)
    {
        if ($bytes < 0 || $depth < 0) {
            throw new InvalidArgumentException('limits are not negative');
        }
    }
}

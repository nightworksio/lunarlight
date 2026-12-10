<?php

declare(strict_types=1);

namespace Lunarlight\Gateway;

use InvalidArgumentException;
use Lunarlight\Bytes\Limits as BytesLimits;

/**
 * The most a session reads of one frame it receives: how many bytes, and how deep.
 *
 * By default 4 MiB, nested 128 deep. Discord's largest dispatch is the guild a bot is in, with its
 * channels, roles and members, which runs to a few hundred kilobytes for a large community and past
 * a megabyte only for the largest; Slack's envelopes are smaller still. 128 is the depth most JSON
 * readers stop at, so whatever reads a dispatch's data next reads it too. A caller that holds a
 * connection to a larger guild raises it.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits extends BytesLimits
{
    /** 4 MiB, the most bytes of a frame read by default, in UTF-8. */
    public const int BYTES = 4 * 1024 * 1024;

    /** The most arrays and objects inside each other read by default. */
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

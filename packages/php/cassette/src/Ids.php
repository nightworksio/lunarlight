<?php

declare(strict_types=1);

namespace Lunarlight\Cassette;

/**
 * The ids a recording renumbers.
 *
 * A service numbers what it makes, so a recording made again has other ids everywhere. Here each
 * run of as many digits as an id has becomes the next of a count, and the same id is the same
 * number throughout the cassette, in a URL, a header or a body: a request for what an earlier
 * response named still asks for it.
 */
final readonly class Ids
{
    /**
     * The ids of `shortest` to `longest` digits, counted from `first`, which should have as many.
     */
    public function __construct(
        public int $shortest,
        public int $longest,
        public int $first,
    ) {}
}

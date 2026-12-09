<?php

declare(strict_types=1);

namespace Lunarlight\Token\Tests;

use Random\Engine;
use Random\RandomException;
use Random\Randomizer;

/**
 * A source of random bytes that gives the bytes it was handed and has none to give once they run
 * out, as a host whose source fails. A `Randomizer` takes at most eight bytes from each draw of an
 * engine of PHP's, so they are given eight at a time.
 */
final class Bytes implements Engine
{
    private function __construct(private string $bytes) {}

    /** A draw of `bytes`, and then of nothing. */
    public static function of(string $bytes): Randomizer
    {
        return new Randomizer(new self($bytes));
    }

    public function generate(): string
    {
        $bytes = substr($this->bytes, 0, 8);
        $this->bytes = substr($this->bytes, 8);

        return $bytes !== '' ? $bytes : throw new RandomException('no more bytes');
    }
}

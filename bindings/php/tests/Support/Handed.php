<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Random\Engine;
use RuntimeException;

/**
 * A source of random bytes that hands the bytes it was given, eight at a time, and has none once
 * they run out: a vector says what is drawn, and where a draw finds no bytes left, as a host with
 * none to give.
 */
final class Handed implements Engine
{
    public function __construct(private string $bytes)
    {
    }

    public function generate(): string
    {
        if ($this->bytes === '') {
            throw new RuntimeException('no bytes are left to draw');
        }
        $next = substr($this->bytes, 0, 8);
        $this->bytes = substr($this->bytes, 8);

        return $next;
    }
}

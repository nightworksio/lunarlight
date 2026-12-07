<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Tests;

use Random\Engine;
use Random\RandomException;

/**
 * A source of random bytes that gives each of its draws as two bytes, big-endian, and has none to
 * give once they run out, as a host whose source fails.
 */
final class Script implements Engine
{
    /** @param list<int> $draws */
    public function __construct(private array $draws) {}

    public function generate(): string
    {
        $draw = array_shift($this->draws) ?? throw new RandomException('no more bytes');

        return \chr($draw >> 8) . \chr($draw & 0xFF);
    }
}

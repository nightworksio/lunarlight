<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use Random\Engine;
use RuntimeException;

/**
 * A source of random bytes that hands each draw it was given as two bytes, big-endian, one draw at a
 * time, and has none once they run out: a vector says what each draw of 16 bits is, and where a draw
 * finds none left, as a host with none to give. A randomizer asks it once for each two bytes it is
 * asked for, so no draw is split or passed over.
 */
final class Draws implements Engine
{
    /** @param list<int> $draws */
    public function __construct(private array $draws)
    {
    }

    public function generate(): string
    {
        $draw = array_shift($this->draws) ?? throw new RuntimeException('no draw is left');

        return pack('n', $draw);
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * A place in a text: the character from 0, the line from 1 and the column from 0.
 *
 * @internal
 */
final readonly class Marker
{
    public function __construct(public int $index, public int $line, public int $col) {}
}

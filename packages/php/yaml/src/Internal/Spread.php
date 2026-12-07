<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * How much a value holds once its aliases are expanded: how many values, how many bytes of text
 * they say, and how many levels of sequences and mappings it spans.
 *
 * @internal
 */
final readonly class Spread
{
    public function __construct(public int $values = 0, public int $bytes = 0, public int $levels = 0) {}
}

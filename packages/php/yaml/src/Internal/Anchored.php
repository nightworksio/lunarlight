<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * A value an anchor is on, and how much it holds.
 *
 * @internal
 */
final readonly class Anchored
{
    public function __construct(public Stored $node, public Spread $spread) {}
}

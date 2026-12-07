<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

/**
 * A level of indentation: the one before it, and whether closing it ends a block. A `-` opens a
 * level for its one entry that ends none, or each entry would end the sequence.
 *
 * @internal
 */
final readonly class Indent
{
    public function __construct(public int $indent, public bool $needsBlockEnd) {}
}

<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

/**
 * A group as it is read: the flags to set again where it closes, its branches before the last,
 * and the parts of its last.
 *
 * @internal
 */
final class Frame
{
    /** @var list<list<Node>> */
    public array $branches = [];

    /** @var list<Node> */
    public array $parts = [];

    public function __construct(public readonly int $flags) {}

    /** What it reads as, each branch one way. */
    public function node(): Node
    {
        return Node::alternation([...$this->branches, $this->parts]);
    }
}

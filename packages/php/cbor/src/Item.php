<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

use Lunarlight\Cbor\Internal\Node;
use SensitiveParameter;

/** One item of a {@see Document}: the outermost, or one a map or an array holds. */
final readonly class Item
{
    /**
     * @internal
     *
     * @param list<Node> $nodes
     */
    public function __construct(
        #[SensitiveParameter]
        private string $bytes,
        #[SensitiveParameter]
        private array $nodes,
        private int $index,
    ) {}

    /** What it is. */
    public function shape(): Shape
    {
        return $this->node()->shape;
    }

    /** The bytes it is written in, head and all it holds, as they were handed over. */
    public function raw(): string
    {
        $node = $this->node();

        return substr($this->bytes, $node->start, $node->end - $node->start);
    }

    /** The integer it is, where it is one. */
    public function integer(): ?Integer
    {
        $value = $this->node()->value;

        return $value instanceof Integer ? $value : null;
    }

    /** The bytes of the byte string it is, where it is one. */
    public function bytes(): ?string
    {
        return $this->shape() === Shape::Bytes ? (string) $this->node()->value : null;
    }

    /** The text it is, where it is a text string. */
    public function text(): ?string
    {
        return $this->shape() === Shape::Text ? (string) $this->node()->value : null;
    }

    /**
     * The items of the array it is, in order, where it is one.
     *
     * @return ?list<Item>
     */
    public function array(): ?array
    {
        return $this->shape() === Shape::Array ? $this->following($this->node()->count) : null;
    }

    /** The entries of the map it is, where it is one. */
    public function map(): ?Entries
    {
        if ($this->shape() !== Shape::Map) {
            return null;
        }
        $items = $this->following($this->node()->count);
        $pairs = [];
        for ($at = 0; $at < \count($items); $at += 2) {
            $pairs[] = [$items[$at], $items[$at + 1]];
        }

        return new Entries($pairs);
    }

    /** The boolean it is, where it is `false` or `true`. */
    public function boolean(): ?bool
    {
        $value = $this->node()->value;

        return \is_bool($value) ? $value : null;
    }

    /** Whether it is `null`. */
    public function isNull(): bool
    {
        return $this->shape() === Shape::Null;
    }

    /** Its node. */
    private function node(): Node
    {
        return $this->nodes[$this->index];
    }

    /**
     * The `count` items after its head, each after all the one before holds.
     *
     * @return list<Item>
     */
    private function following(int $count): array
    {
        $items = [];
        $next = $this->index + 1;
        for ($left = $count; $left > 0; $left--) {
            $items[] = new self($this->bytes, $this->nodes, $next);
            $next = $this->nodes[$next]->next;
        }

        return $items;
    }
}

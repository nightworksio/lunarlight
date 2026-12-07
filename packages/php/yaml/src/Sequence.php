<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Countable;
use Lunarlight\Yaml\Internal\Stored;
use SensitiveParameter;
use SensitiveParameterValue;

/** The items of a sequence. */
final readonly class Sequence implements Countable
{
    private SensitiveParameterValue $items;

    /**
     * @param list<Stored> $items
     *
     * @internal
     */
    public function __construct(#[SensitiveParameter] array $items)
    {
        $this->items = new SensitiveParameterValue($items);
    }

    /** How many items it has. */
    public function count(): int
    {
        return \count($this->stored());
    }

    /** The item at `index`, from 0. */
    public function get(int $index): ?Node
    {
        $item = $this->stored()[$index] ?? null;

        return $item === null ? null : new Node($item);
    }

    /**
     * Every item, in the order they are written.
     *
     * @return list<Node>
     */
    public function items(): array
    {
        return array_map(static fn(Stored $item): Node => new Node($item), $this->stored());
    }

    /** @return array{items: int} */
    public function __debugInfo(): array
    {
        return ['items' => $this->count()];
    }

    /** @return list<Stored> */
    private function stored(): array
    {
        /** @var list<Stored> */
        return $this->items->getValue();
    }
}

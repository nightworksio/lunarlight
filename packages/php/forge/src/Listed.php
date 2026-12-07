<?php

declare(strict_types=1);

namespace Lunarlight\Forge;

use SensitiveParameter;

/**
 * What a listing found: its items in the order the forge listed them, and whether they are all it
 * lists.
 *
 * @template T of object
 */
final readonly class Listed
{
    /**
     * @param list<T> $items
     *
     * @internal
     */
    public function __construct(#[SensitiveParameter] private array $items, private bool $whole) {}

    /** @return list<T> the items */
    public function items(): array
    {
        return $this->items;
    }

    /**
     * Whether they are every item the forge lists: not where the listing stopped at the most items
     * or pages it reads, with more to read.
     */
    public function whole(): bool
    {
        return $this->whole;
    }
}

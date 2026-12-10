<?php

declare(strict_types=1);

namespace Lunarlight\Cbor;

use Countable;
use SensitiveParameter;

/**
 * The entries of a map, each key with its value, the keys in the order they are written in, which
 * is the order of their bytes. No key is written twice, so a key looked up has one value at most.
 */
final readonly class Entries implements Countable
{
    /**
     * @internal
     *
     * @param list<array{Item, Item}> $pairs
     */
    public function __construct(#[SensitiveParameter] private array $pairs) {}

    /**
     * Each key with its value, in order.
     *
     * @return list<array{Item, Item}>
     */
    public function pairs(): array
    {
        return $this->pairs;
    }

    /** How many keys the map has. */
    public function count(): int
    {
        return \count($this->pairs);
    }

    /** The value of the key that is the integer `key`, where the map has one. */
    public function integer(int $key): ?Item
    {
        foreach ($this->pairs as [$found, $value]) {
            if ($found->integer()?->toInt() === $key) {
                return $value;
            }
        }

        return null;
    }

    /** The value of the key that is the text `key`, where the map has one. */
    public function text(#[SensitiveParameter] string $key): ?Item
    {
        foreach ($this->pairs as [$found, $value]) {
            if ($found->text() === $key) {
                return $value;
            }
        }

        return null;
    }
}

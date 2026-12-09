<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * PHP's array functions that call back, with the list kept out of a stack trace.
 *
 * A built-in function that calls back keeps its own frame in a trace thrown from the callback,
 * with every argument it was handed, the whole list among them, and `#[\SensitiveParameter]`
 * cannot go on a built-in function. Each of these walks the list in a `foreach`, which adds no
 * frame, and its own frame keeps the list out. Each answers what its built-in answers, and hands
 * the callback what the built-in hands it.
 *
 * @internal
 */
final class Lists
{
    /**
     * What `each` answers for every item of `items`, by the item's key, as `array_map` answers
     * with one list.
     *
     * @template K of array-key
     * @template T
     * @template U
     *
     * @param callable(T): U $each
     * @param array<K, T> $items
     *
     * @return ($items is list<T> ? list<U> : array<K, U>)
     */
    public static function map(callable $each, #[SensitiveParameter] array $items): array
    {
        $mapped = [];
        foreach ($items as $key => $item) {
            $mapped[$key] = $each($item);
        }

        return $mapped;
    }

    /**
     * The items of `items` that `keep` answers true for, by their keys, as `array_filter` answers
     * with a callback.
     *
     * @template K of array-key
     * @template T
     *
     * @param array<K, T> $items
     * @param callable(T): bool $keep
     *
     * @return array<K, T>
     */
    public static function filter(#[SensitiveParameter] array $items, callable $keep): array
    {
        $kept = [];
        foreach ($items as $key => $item) {
            if ($keep($item)) {
                $kept[$key] = $item;
            }
        }

        return $kept;
    }

    /**
     * Whether `holds` answers true for some item of `items`, as `array_any` answers.
     *
     * @template K of array-key
     * @template T
     *
     * @param array<K, T> $items
     * @param callable(T, K): bool $holds
     */
    public static function any(#[SensitiveParameter] array $items, callable $holds): bool
    {
        foreach ($items as $key => $item) {
            if ($holds($item, $key)) {
                return true;
            }
        }

        return false;
    }

    /**
     * Whether `holds` answers true for every item of `items`, as `array_all` answers.
     *
     * @template K of array-key
     * @template T
     *
     * @param array<K, T> $items
     * @param callable(T, K): bool $holds
     */
    public static function all(#[SensitiveParameter] array $items, callable $holds): bool
    {
        foreach ($items as $key => $item) {
            if (!$holds($item, $key)) {
                return false;
            }
        }

        return true;
    }

    /**
     * The first item of `items` that `holds` answers true for, or null where there is none, as
     * `array_find` answers.
     *
     * @template K of array-key
     * @template T
     *
     * @param array<K, T> $items
     * @param callable(T, K): bool $holds
     *
     * @return T|null
     */
    public static function find(#[SensitiveParameter] array $items, callable $holds): mixed
    {
        foreach ($items as $key => $item) {
            if ($holds($item, $key)) {
                return $item;
            }
        }

        return null;
    }

    /**
     * `items` folded into one value from `initial`, as `array_reduce` folds them.
     *
     * @template T
     * @template U
     *
     * @param array<array-key, T> $items
     * @param callable(U, T): U $fold
     * @param U $initial
     *
     * @return U
     */
    public static function reduce(
        #[SensitiveParameter]
        array $items,
        callable $fold,
        #[SensitiveParameter]
        mixed $initial,
    ): mixed {
        $folded = $initial;
        foreach ($items as $item) {
            $folded = $fold($folded, $item);
        }

        return $folded;
    }

    /**
     * The items of `items` in the order `order` puts them, as `usort` sorts them: a list, and two
     * items `order` puts level keep the order they had.
     *
     * It sorts each half and merges the two, so it compares about as often as `usort` does, and
     * each of its frames keeps the list out as the first does.
     *
     * @template T
     *
     * @param array<array-key, T> $items
     * @param callable(T, T): int $order
     *
     * @return list<T>
     */
    public static function sorted(#[SensitiveParameter] array $items, callable $order): array
    {
        $count = \count($items);
        if ($count < 2) {
            return array_values($items);
        }
        $half = intdiv($count, 2);
        $left = self::sorted(\array_slice($items, 0, $half), $order);
        $right = self::sorted(\array_slice($items, $half), $order);
        $merged = [];
        $fromLeft = 0;
        $fromRight = 0;
        while ($fromLeft < $half && $fromRight < $count - $half) {
            // The left item goes first where the two are level, which keeps the order.
            if ($order($left[$fromLeft], $right[$fromRight]) <= 0) {
                $merged[] = $left[$fromLeft++];
            } else {
                $merged[] = $right[$fromRight++];
            }
        }

        return [...$merged, ...\array_slice($left, $fromLeft), ...\array_slice($right, $fromRight)];
    }
}

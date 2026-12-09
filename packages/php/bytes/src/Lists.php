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
     * It merges runs that double in length, so it compares about as often as `usort` does.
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
        $sorted = array_values($items);
        $count = \count($sorted);
        for ($run = 1; $run < $count; $run *= 2) {
            $merged = [];
            for ($start = 0; $start < $count; $start += 2 * $run) {
                $left = $start;
                $middle = min($start + $run, $count);
                $right = $middle;
                $end = min($start + 2 * $run, $count);
                while ($left < $middle && $right < $end) {
                    // The left item goes first where the two are level, which keeps the order.
                    if ($order($sorted[$left], $sorted[$right]) <= 0) {
                        $merged[] = $sorted[$left++];
                    } else {
                        $merged[] = $sorted[$right++];
                    }
                }
                while ($left < $middle) {
                    $merged[] = $sorted[$left++];
                }
                while ($right < $end) {
                    $merged[] = $sorted[$right++];
                }
            }
            $sorted = $merged;
        }

        return $sorted;
    }
}

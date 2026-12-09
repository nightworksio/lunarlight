<?php

declare(strict_types=1);

namespace Lunarlight\Bytes\Tests;

use Closure;
use LogicException;
use Lunarlight\Bytes\Lists;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use SensitiveParameter;
use SensitiveParameterValue;
use Throwable;

final class ListsTest extends TestCase
{
    /** A list of items with keys of both kinds, a null and a false among them. */
    private const array ITEMS = ['b' => 2, 0 => null, 'a' => 1, 7 => false, 'c' => 3];

    public function testEachAnswersWhatItsBuiltInAnswers(): void
    {
        $double = static fn(mixed $item): mixed => \is_int($item) ? $item * 2 : $item;
        self::assertSame(array_map($double, self::ITEMS), Lists::map($double, self::ITEMS));
        self::assertSame([], Lists::map($double, []));
        self::assertSame([2, 4], Lists::map($double, [1, 2]));
        $kept = static fn(mixed $item): bool => $item !== null && $item !== 2;
        self::assertSame(array_filter(self::ITEMS, $kept), Lists::filter(self::ITEMS, $kept));
        self::assertSame([], Lists::filter([1, 2], static fn(): bool => false));
        foreach ([1, 3, 4, null] as $wanted) {
            $is = static fn(mixed $item): bool => $item === $wanted;
            self::assertSame(array_any(self::ITEMS, $is), Lists::any(self::ITEMS, $is), (string) $wanted);
            self::assertSame(array_find(self::ITEMS, $is), Lists::find(self::ITEMS, $is), (string) $wanted);
        }
        foreach ([static fn(mixed $item): bool => $item !== 4, static fn(mixed $item): bool => $item !== 3] as $holds) {
            self::assertSame(array_all(self::ITEMS, $holds), Lists::all(self::ITEMS, $holds));
        }
        self::assertTrue(Lists::all([], static fn(): bool => false));
        self::assertFalse(Lists::any([], static fn(): bool => true));
        $sum = static fn(int $sum, mixed $item): int => $sum + (\is_int($item) ? $item : 10);
        self::assertSame(array_reduce(self::ITEMS, $sum, 100), Lists::reduce(self::ITEMS, $sum, 100));
        self::assertSame(5, Lists::reduce([], $sum, 5));
    }

    public function testACallbackOfAnyFindIsHandedTheKeyAsItsBuiltInHandsIt(): void
    {
        $keys = [];
        $seen = static function (mixed $item, int|string $key) use (&$keys): bool {
            $keys[] = $key;

            return $key === 'a';
        };
        self::assertTrue(Lists::any(self::ITEMS, $seen));
        self::assertSame(1, Lists::find(self::ITEMS, $seen));
        self::assertFalse(Lists::all(self::ITEMS, static fn(mixed $item, int|string $key): bool => $key !== 'a'));
        self::assertSame(['b', 0, 'a', 'b', 0, 'a'], $keys);
    }

    /** @return iterable<string, array{list<int>}> */
    public static function lists(): iterable
    {
        yield 'none' => [[]];
        yield 'one' => [[5]];
        yield 'two in order' => [[1, 2]];
        yield 'two out of order' => [[2, 1]];
        yield 'an odd number' => [[5, 3, 9, 1, 7]];
        yield 'level ones' => [[3, 1, 3, 2, 1, 3, 2]];
        yield 'halves of unlike lengths' => [[9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 11, 10, 12]];
        yield 'a length that halves to the end' => [[8, 7, 6, 5, 4, 3, 2, 1]];
        yield 'already sorted' => [[1, 2, 3, 4, 5, 6, 7, 8, 9]];
    }

    /** @param list<int> $numbers */
    #[DataProvider('lists')]
    public function testItemsAreSortedAsUsortSortsThem(array $numbers): void
    {
        // Each item is a pair, its number and where it was, so a sort that is not stable shows.
        $items = array_map(null, $numbers, array_keys($numbers));
        $order = static fn(array $one, array $other): int => $one[0] <=> $other[0];
        $sorted = $items;
        usort($sorted, $order);
        self::assertSame($sorted, Lists::sorted($items, $order));
        // Keys that are not a list's are dropped, as `usort` drops them.
        $keyed = array_combine(array_map(static fn(int $key): string => "k{$key}", array_keys($items)), $items);
        self::assertSame($sorted, Lists::sorted($keyed, $order));
    }

    public function testKeysAreDroppedWhereThereIsNothingToSort(): void
    {
        self::assertSame([5], Lists::sorted(['a' => 5], static fn(int $one, int $other): int => $one <=> $other));
        self::assertSame([5], Lists::sorted([3 => 5], static fn(int $one, int $other): int => $one <=> $other));
    }

    /** @return iterable<string, array{Closure(Closure): mixed}> */
    public static function walks(): iterable
    {
        yield 'map' => [static fn(Closure $each): mixed => Lists::map($each, ['s3cr3t'])];
        yield 'filter' => [static fn(Closure $each): mixed => Lists::filter(['s3cr3t'], $each)];
        yield 'any' => [static fn(Closure $each): mixed => Lists::any(['s3cr3t'], $each)];
        yield 'all' => [static fn(Closure $each): mixed => Lists::all(['s3cr3t'], $each)];
        yield 'find' => [static fn(Closure $each): mixed => Lists::find(['s3cr3t'], $each)];
        yield 'reduce' => [static fn(Closure $each): mixed => Lists::reduce(['s3cr3t'], $each, 's3cr3t')];
        yield 'sorted' => [static fn(Closure $each): mixed => Lists::sorted(['s3cr3t', 's3cr3t'], $each)];
    }

    /**
     * A trace thrown from a callback that keeps what it is handed out holds no item of the list:
     * no built-in function's frame is in it, and the frame of `Lists` keeps the list out.
     *
     * @param Closure(Closure): mixed $walk
     */
    #[DataProvider('walks')]
    public function testATraceThrownFromTheCallbackHoldsNoItem(Closure $walk): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            // The callback keeps what it is handed out, as a package's callback does.
            $walk(static fn(#[SensitiveParameter] mixed ...$handed): never => throw new LogicException('thrown'));
            self::fail('the callback was not called');
        } catch (LogicException $thrown) {
            self::assertFalse(self::shows($thrown));
            $frame = array_find(
                $thrown->getTrace(),
                static fn(array $frame): bool => ($frame['class'] ?? '') === Lists::class,
            );
            self::assertIsArray($frame);
            self::assertContainsOnlyInstancesOf(SensitiveParameterValue::class, array_filter(
                $frame['args'] ?? [],
                static fn(mixed $argument): bool => !$argument instanceof Closure,
            ));
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
    }

    /** The built-in function does show the list, which is why these are written: the rule is not idle. */
    public function testABuiltInThatCallsBackShowsTheList(): void
    {
        $ignored = ini_set('zend.exception_ignore_args', '0');
        try {
            array_map(
                static fn(#[SensitiveParameter] mixed $item): never => throw new LogicException('thrown'),
                ['s3cr3t'],
            );
        } catch (LogicException $thrown) {
            self::assertTrue(self::shows($thrown));
        } finally {
            ini_set('zend.exception_ignore_args', (string) $ignored);
        }
    }

    /** Whether a frame of `thrown`'s trace was handed the text `s3cr3t`, alone or in a list. */
    private static function shows(Throwable $thrown): bool
    {
        $handed = array_column($thrown->getTrace(), 'args');
        while ($handed !== []) {
            $argument = array_pop($handed);
            if ($argument === 's3cr3t') {
                return true;
            }
            if (\is_array($argument)) {
                array_push($handed, ...array_values($argument));
            }
        }

        return false;
    }
}

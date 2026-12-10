<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\HeldComparator;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\ExpectationFailedException;
use PHPUnit\Framework\TestCase;
use SebastianBergmann\Comparator\ComparisonFailure;
use SebastianBergmann\Comparator\Factory;
use SensitiveParameterValue;

/**
 * Two objects that hold a caller's data in a `SensitiveParameterValue` are equal where what they
 * hold is, as the bootstrap registers the comparator for every package's tests, and a failure
 * shows neither.
 */
final class HeldComparatorTest extends TestCase
{
    public function testTheBootstrapComparesWhatAValueHolds(): void
    {
        $comparator = Factory::getInstance()->getComparatorFor(
            new SensitiveParameterValue('a'),
            new SensitiveParameterValue('a'),
        );
        self::assertInstanceOf(HeldComparator::class, $comparator);
        self::assertFalse($comparator->accepts(new SensitiveParameterValue('a'), 'a'));
        self::assertFalse($comparator->accepts('a', new SensitiveParameterValue('a')));
        self::assertEquals(self::holding(['x' => [1, 'hunter2']]), self::holding(['x' => [1, 'hunter2']]));
        self::assertNotEquals(self::holding('hunter2'), self::holding('hunter3'));
        self::assertEqualsWithDelta(self::holding(1.0), self::holding(1.05), 0.1);
        self::assertEqualsCanonicalizing(self::holding(['b', 'a']), self::holding(['a', 'b']));
        self::assertEqualsIgnoringCase(self::holding('HUNTER2'), self::holding('hunter2'));
        self::assertNotEquals(self::holding('HUNTER2'), self::holding('hunter2'));
        // Values of two types are compared as two of those types are, whichever comes first.
        self::assertNotEquals(self::holding([1]), self::holding('1'));
        self::assertNotEquals(self::holding('1'), self::holding([1]));
    }

    /** Asked as a comparator is, with nothing more, it compares exactly, in order and in case. */
    public function testItComparesExactlyWhereNothingMoreIsAsked(): void
    {
        $comparator = Factory::getInstance()->getComparatorFor(
            new SensitiveParameterValue(1),
            new SensitiveParameterValue(1),
        );
        foreach ([[1.0, 1.05], [['b', 'a'], ['a', 'b']], ['HUNTER2', 'hunter2']] as [$one, $other]) {
            try {
                $comparator->assertEquals(new SensitiveParameterValue($one), new SensitiveParameterValue($other));
                self::fail('two values that differ are equal');
            } catch (ComparisonFailure $failure) {
                self::assertStringContainsString('neither is shown', $failure->getMessage());
            }
        }
    }

    /** @return iterable<string, array{mixed, mixed, string}> */
    public static function differing(): iterable
    {
        yield 'two values' => [
            new SensitiveParameterValue(['token' => 'hunter2']),
            new SensitiveParameterValue(['token' => 'hunter3']),
            'neither is shown',
        ];
        yield 'two objects that hold them' => [
            self::holding(['token' => 'hunter2']),
            self::holding(['token' => 'hunter3']),
            'two objects are equal',
        ];
    }

    #[DataProvider('differing')]
    public function testAFailureShowsNeitherValue(mixed $expected, mixed $actual, string $said): void
    {
        try {
            self::assertEquals($expected, $actual);
        } catch (ExpectationFailedException $failure) {
            $shown = $failure->getMessage() . $failure->getComparisonFailure()?->toString();
            self::assertStringContainsString($said, $shown);
            self::assertStringNotContainsString('hunter', $shown);

            return;
        }
        self::fail('two values that differ are equal');
    }

    /** An object that holds `value` as a class that keeps a caller's data out of a dump holds it. */
    private static function holding(mixed $value): object
    {
        return new class (new SensitiveParameterValue($value)) {
            public function __construct(private readonly SensitiveParameterValue $held) {}

            public function held(): SensitiveParameterValue
            {
                return $this->held;
            }
        };
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Tests;

use Lunarlight\MessageFormat\Internal\Decimal;
use Lunarlight\MessageFormat\Internal\Digits;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * The digits a number is rounded to and written with, which are ICU4X's: the vectors ask few
 * of the modes and increments, and the hand-off test holds the rest to the extension.
 */
final class DecimalTest extends TestCase
{
    /** @return iterable<string, array{string, int, int, int, string}> */
    public static function rounding(): iterable
    {
        yield 'half even, down to the even digit' => ['1.25', -1, Decimal::HALF_EVEN, 1, '1.2'];
        yield 'half even, up to the even digit' => ['1.35', -1, Decimal::HALF_EVEN, 1, '1.4'];
        yield 'half expand' => ['1.25', -1, Decimal::HALF_EXPAND, 1, '1.3'];
        yield 'half trunc' => ['1.25', -1, Decimal::HALF_TRUNC, 1, '1.2'];
        yield 'half trunc above half' => ['1.251', -1, Decimal::HALF_TRUNC, 1, '1.3'];
        yield 'expand' => ['1.21', -1, Decimal::EXPAND, 1, '1.3'];
        yield 'trunc' => ['1.29', -1, Decimal::TRUNC, 1, '1.2'];
        yield 'ceil below zero' => ['-1.21', -1, Decimal::CEIL, 1, '-1.2'];
        yield 'ceil' => ['1.21', -1, Decimal::CEIL, 1, '1.3'];
        yield 'floor below zero' => ['-1.21', -1, Decimal::FLOOR, 1, '-1.3'];
        yield 'floor' => ['1.29', -1, Decimal::FLOOR, 1, '1.2'];
        yield 'half ceil below zero' => ['-1.25', -1, Decimal::HALF_CEIL, 1, '-1.2'];
        yield 'half ceil' => ['1.25', -1, Decimal::HALF_CEIL, 1, '1.3'];
        yield 'half floor below zero' => ['-1.25', -1, Decimal::HALF_FLOOR, 1, '-1.3'];
        yield 'half floor' => ['1.25', -1, Decimal::HALF_FLOOR, 1, '1.2'];
        yield 'a carry through every digit' => ['9.99', -1, Decimal::EXPAND, 1, '10.0'];
        yield 'a carry into one digit' => ['1.99', -1, Decimal::EXPAND, 1, '2.0'];
        yield 'to the hundreds' => ['1234', 2, Decimal::HALF_EXPAND, 1, '1200'];
        yield 'above the first digit, up' => ['0.007', -1, Decimal::EXPAND, 1, '0.1'];
        yield 'above the first digit, down' => ['0.007', -1, Decimal::TRUNC, 1, '0.0'];
        yield 'zero' => ['0', -2, Decimal::EXPAND, 25, '0.00'];
        yield 'rounded already' => ['1.2', -1, Decimal::EXPAND, 1, '1.2'];

        yield 'by 2, below half' => ['1.23', -1, Decimal::HALF_EXPAND, 2, '1.2'];
        yield 'by 2, half to the even multiple below' => ['1.3', -1, Decimal::HALF_EVEN, 2, '1.2'];
        yield 'by 2, half to the even multiple above' => ['1.1', -1, Decimal::HALF_EVEN, 2, '1.2'];
        yield 'by 2, above half' => ['1.31', -1, Decimal::HALF_TRUNC, 2, '1.4'];
        yield 'by 2, expand' => ['1.35', -1, Decimal::EXPAND, 2, '1.4'];
        yield 'by 2, expand with a carry' => ['1.95', -1, Decimal::EXPAND, 2, '2.0'];
        yield 'by 2, trunc' => ['1.35', -1, Decimal::TRUNC, 2, '1.2'];
        yield 'by 2, rounded already' => ['1.4', -1, Decimal::EXPAND, 2, '1.4'];
        yield 'by 2, an odd last digit' => ['1.3', -1, Decimal::EXPAND, 2, '1.4'];
        yield 'by 2, above the first digit' => ['0.007', -1, Decimal::EXPAND, 2, '0.2'];

        yield 'by 5, below half' => ['1.23', -1, Decimal::HALF_EXPAND, 5, '1.0'];
        yield 'by 5, half to the even multiple below' => ['1.25', -1, Decimal::HALF_EVEN, 5, '1.0'];
        yield 'by 5, half to the even multiple above' => ['1.75', -1, Decimal::HALF_EVEN, 5, '2.0'];
        yield 'by 5, above half' => ['1.4', -1, Decimal::HALF_EXPAND, 5, '1.5'];
        yield 'by 5, expand to five' => ['1.2', -1, Decimal::EXPAND, 5, '1.5'];
        yield 'by 5, expand to ten' => ['1.6', -1, Decimal::EXPAND, 5, '2.0'];
        yield 'by 5, trunc to five' => ['1.6', -1, Decimal::TRUNC, 5, '1.5'];
        yield 'by 5, trunc to zero' => ['1.4', -1, Decimal::TRUNC, 5, '1.0'];
        yield 'by 5, rounded already' => ['1.5', -1, Decimal::TRUNC, 5, '1.5'];
        yield 'by 5, above the first digit' => ['0.007', -1, Decimal::EXPAND, 5, '0.5'];

        yield 'by 25, below half' => ['1.3', -2, Decimal::HALF_EXPAND, 25, '1.25'];
        yield 'by 25, half to the even multiple above' => ['1.375', -2, Decimal::HALF_EVEN, 25, '1.50'];
        yield 'by 25, half to the even multiple below' => ['1.125', -2, Decimal::HALF_EVEN, 25, '1.00'];
        yield 'by 25, half at 87.5' => ['1.875', -2, Decimal::HALF_EVEN, 25, '2.00'];
        yield 'by 25, half at 62.5' => ['1.625', -2, Decimal::HALF_EVEN, 25, '1.50'];
        yield 'by 25, expand to 25' => ['1.1', -2, Decimal::EXPAND, 25, '1.25'];
        yield 'by 25, expand to 50' => ['1.3', -2, Decimal::EXPAND, 25, '1.50'];
        yield 'by 25, expand to 75' => ['1.6', -2, Decimal::EXPAND, 25, '1.75'];
        yield 'by 25, expand to 100' => ['1.8', -2, Decimal::EXPAND, 25, '2.00'];
        yield 'by 25, expand with a carry through every digit' => ['9.8', -2, Decimal::EXPAND, 25, '10.00'];
        yield 'by 25, expand from one digit' => ['0.07', -2, Decimal::EXPAND, 25, '0.25'];
        yield 'by 25, expand from above the first digit' => ['0.007', -2, Decimal::EXPAND, 25, '0.25'];
        yield 'by 25, trunc to zero' => ['1.2', -2, Decimal::TRUNC, 25, '1.00'];
        yield 'by 25, trunc to 25' => ['1.3', -2, Decimal::TRUNC, 25, '1.25'];
        yield 'by 25, trunc to 50' => ['1.6', -2, Decimal::TRUNC, 25, '1.50'];
        yield 'by 25, trunc to 75' => ['1.8', -2, Decimal::TRUNC, 25, '1.75'];
        yield 'by 25, trunc from one digit' => ['0.07', -2, Decimal::TRUNC, 25, '0.00'];
        yield 'by 25, rounded at 25' => ['1.25', -2, Decimal::EXPAND, 25, '1.25'];
        yield 'by 25, rounded at 75' => ['1.75', -2, Decimal::EXPAND, 25, '1.75'];
        yield 'by 25, rounded at 50' => ['1.5', -2, Decimal::EXPAND, 25, '1.50'];
        yield 'by 25, rounded far above' => ['3', -2, Decimal::EXPAND, 25, '3.00'];
        yield 'by 25, not rounded at 50' => ['1.45', -2, Decimal::EXPAND, 25, '1.50'];
        yield 'by 25, not rounded at a multiple of ten' => ['1.4', -2, Decimal::EXPAND, 25, '1.50'];
    }

    #[DataProvider('rounding')]
    public function testANumberIsRoundedAsIcu4xRoundsIt(
        string $number,
        int $position,
        int $mode,
        int $increment,
        string $rounded,
    ): void {
        $decimal = Decimal::number($number);
        self::assertNotNull($decimal);
        $decimal->round($position, $mode, $increment);
        self::assertSame($rounded, (string) $decimal);
    }

    public function testANumberWithTooManyDigitsIsNone(): void
    {
        self::assertNull(Decimal::number('1' . str_repeat('0', 400)));
        self::assertNotNull(Decimal::number('1' . str_repeat('0', 399)));
        self::assertNull(Decimal::number('0.' . str_repeat('0', 400) . '1'));
        self::assertNull(Decimal::number(str_repeat('1', 32769)));
        self::assertNull(Decimal::number('1e40000'));
        self::assertNull(Decimal::number('0e1'));
        self::assertNull(Decimal::number('01'));
        self::assertSame('1000', (string) Decimal::number('1e3'));
        self::assertSame('0.0012', (string) Decimal::number('12e-4'));
    }

    public function testAFloatIsWrittenAsRustWritesIt(): void
    {
        self::assertNull(Decimal::float(INF));
        self::assertNull(Decimal::float(NAN));
        self::assertSame('0', (string) Decimal::float(0.0));
        self::assertSame('-0', (string) Decimal::float(-0.0));
        self::assertSame('100', (string) Decimal::float(100.0));
        self::assertSame('0.1', (string) Decimal::float(0.1));
        self::assertSame('1.5', (string) Decimal::float(1.5));
        self::assertSame('0.0001', (string) Decimal::float(1e-4));
        self::assertSame('100000000000000000000', (string) Decimal::float(1e20));
        self::assertSame('0.30000000000000004', (string) Decimal::float(0.1 + 0.2));
    }

    public function testANumberIsMovedByPowersOfTenUntilNoneIsLeft(): void
    {
        $number = Decimal::number('1.5');
        self::assertNotNull($number);
        $number->multiplyPow10(2);
        self::assertSame('150', (string) $number);
        $number->multiplyPow10(-3);
        self::assertSame('0.150', (string) $number);
        $number->trimStart();
        self::assertSame('0.150', (string) $number);
        $number->multiplyPow10(40_000);
        self::assertTrue($number->isZero());
        self::assertSame('0', (string) $number);
    }

    public function testZerosAreWrittenAndLeftOut(): void
    {
        $number = Decimal::number('12.50');
        self::assertNotNull($number);
        $number->padStart(4);
        self::assertSame('0012.50', (string) $number);
        $number->trimStart();
        $number->trimEnd();
        self::assertSame('12.5', (string) $number);
        $number->padEnd(-3);
        self::assertSame('12.500', (string) $number);
        $number->trimEndIfInteger();
        self::assertSame('12.500', (string) $number);
        $whole = Decimal::number('12.00');
        self::assertNotNull($whole);
        $whole->trimEndIfInteger();
        self::assertSame('12', (string) $whole);
        self::assertSame('13', (string) Decimal::number('12.5')?->rounded());
        self::assertFalse(Decimal::integer(7)->isZero());
    }

    public function testTheSignIsShownAsItIsAsked(): void
    {
        $shown = [];
        foreach (['auto', 'always', 'exceptZero', 'negative', 'never'] as $display) {
            foreach (['-1', '1', '0', '-0'] as $text) {
                $number = Decimal::number($text);
                self::assertNotNull($number);
                $number->signDisplay($display);
                $shown[$display][] = (string) $number;
            }
        }
        self::assertSame([
            'auto' => ['-1', '1', '0', '-0'],
            'always' => ['-1', '+1', '+0', '-0'],
            'exceptZero' => ['-1', '+1', '0', '0'],
            'negative' => ['-1', '1', '0', '0'],
            'never' => ['1', '1', '0', '0'],
        ], $shown);
    }

    public function testANumberIsAddedToAsA128BitInteger(): void
    {
        self::assertSame('3.5', (string) Decimal::number('1.5')?->plus(2));
        self::assertSame('-0.5', (string) Decimal::number('1.5')?->plus(-2));
        self::assertSame('1.5', (string) Decimal::number('1.5')?->plus(0));
        self::assertNull(Decimal::number('0.' . str_repeat('0', 38) . '1')?->plus(1));
        self::assertNull(Decimal::number('170141183460469231731687303715884105727')?->plus(1));
        self::assertNull(Decimal::number('1.' . str_repeat('0', 20))?->plus(\PHP_INT_MAX));
    }

    public function testDigitsAreAddedWithin128Bits(): void
    {
        $most = '170141183460469231731687303715884105727';
        self::assertSame($most, Digits::sum($most, '0'));
        self::assertNull(Digits::sum($most, '1'));
        self::assertNull(Digits::sum('1' . $most, '0'));
        self::assertNull(Digits::sum('0', '-1' . $most));
        self::assertSame('-170141183460469231731687303715884105728', Digits::sum('-' . $most, '-1'));
        self::assertNull(Digits::sum('-' . $most, '-2'));
        self::assertSame('0', Digits::sum('-5', '5'));
        self::assertSame('-3', Digits::sum('2', '-5'));
        self::assertSame('3', Digits::sum('-2', '5'));
        self::assertSame('7', Digits::sum('002', '05'));
    }
}

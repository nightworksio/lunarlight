<?php

declare(strict_types=1);

namespace Lunarlight\Units\Tests;

use InvalidArgumentException;
use Lunarlight\Units\Bare;
use Lunarlight\Units\Internal\Exact;
use Lunarlight\Units\Places;
use Lunarlight\Units\Reason;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\Unit;
use Lunarlight\Units\UnitsError;
use Lunarlight\Units\Written;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class SizeTest extends TestCase
{
    private const int KIB = 1 << 10;

    private const int MIB = 1 << 20;

    private const int GIB = 1 << 30;

    public function testEachUnitIsItsStepTimesTheOneBefore(): void
    {
        foreach (System::cases() as $system) {
            $units = $system->units();
            self::assertSame(Unit::Byte, $units[0]);
            for ($at = 1; $at < \count($units); ++$at) {
                self::assertSame($units[$at - 1]->bytes() * $system->step(), $units[$at]->bytes());
            }
        }
        self::assertSame(10 ** 18, Unit::Exabyte->bytes());
        self::assertSame(2 ** 60, Unit::Exbibyte->bytes());
    }

    /** @return array<string, array{int, System, string}> */
    public static function written(): array
    {
        return [
            'nothing' => [0, System::Binary, '0 B'],
            'bytes' => [512, System::Binary, '512 B'],
            'half a kibibyte more' => [1536, System::Binary, '1.5 KiB'],
            'three mebibytes' => [3 * self::MIB, System::Binary, '3.0 MiB'],
            'ten and a half gibibytes' => [10 * self::GIB + 512 * self::MIB, System::Binary, '10.5 GiB'],
            'a gigabyte and a half' => [1_500_000_000, System::Decimal, '1.5 GB'],
            'a gigabyte and a half in binary' => [1_500_000_000, System::Binary, '1.4 GiB'],
            'a kilobyte' => [1000, System::Decimal, '1.0 kB'],
            'bytes below a kibibyte' => [1023, System::Binary, '1023 B'],
            'rounded not cut' => [2 * self::GIB - 1, System::Binary, '2.0 GiB'],
            'a half is the larger' => [1_050_000, System::Decimal, '1.1 MB'],
            'just below a half' => [1_049_999, System::Decimal, '1.0 MB'],
            'rounded up to the next unit' => [999_950, System::Decimal, '1.0 MB'],
            'just below the next unit' => [999_949, System::Decimal, '999.9 kB'],
            'rounded up to the next binary unit' => [self::MIB - 51, System::Binary, '1.0 MiB'],
            'just below the next binary unit' => [self::MIB - 52, System::Binary, '1023.9 KiB'],
            'a thousand kibibytes' => [1000 * self::KIB, System::Binary, '1000.0 KiB'],
            'the most bytes' => [PHP_INT_MAX, System::Decimal, '9.2 EB'],
            'the most bytes in binary' => [PHP_INT_MAX, System::Binary, '8.0 EiB'],
        ];
    }

    #[DataProvider('written')]
    public function testASizeIsWrittenInTheLargestUnitItFills(int $bytes, System $system, string $text): void
    {
        self::assertSame($text, Size::write($bytes, $system));
    }

    public function testPlacesAreAsManyAsAskedForAndKeptWhenZero(): void
    {
        $three = Places::of(3);
        $none = Places::of(0);
        self::assertSame('1.500 GB', Size::write(1_500_000_000, System::Decimal, $three));
        self::assertSame('1.050 GB', Size::write(1_050_000_000, System::Decimal, $three));
        self::assertSame('1.177 MiB', Size::write(1_234_567, System::Binary, $three));
        self::assertSame('2 GB', Size::write(1_500_000_000, System::Decimal, $none));
        self::assertSame('1 GB', Size::write(1_499_999_999, System::Decimal, $none));
        self::assertSame('1 MB', Size::write(999_500, System::Decimal, $none));
        self::assertSame('512 B', Size::write(512, System::Decimal, $three));
        self::assertSame('9.223 EB', Size::write(PHP_INT_MAX, System::Decimal, $three));
        self::assertNull(Places::of(4));
        self::assertNull(Places::of(-1));
        self::assertSame(1, Places::one()->get());
    }

    public function testThePartsAreTheNumberAndTheUnit(): void
    {
        $written = Written::of(1_050_000_000, System::Decimal, Places::of(3));
        self::assertSame(
            [1, 50, 3, Unit::Gigabyte],
            [$written->whole(), $written->fraction(), $written->places(), $written->unit()],
        );
        $bytes = Written::of(512, System::Binary);
        self::assertSame(
            [512, 0, 0, Unit::Byte],
            [$bytes->whole(), $bytes->fraction(), $bytes->places(), $bytes->unit()],
        );
    }

    public function testANegativeCountIsNoSize(): void
    {
        $this->expectException(InvalidArgumentException::class);
        $this->expectExceptionMessage('a size is a count of bytes, not -1');
        Size::write(-1, System::Decimal);
    }

    public function testRoundingIsExactInWholeNumbers(): void
    {
        self::assertSame(PHP_INT_MAX, Exact::rounded(PHP_INT_MAX, 1, 1));
        self::assertSame(1, Exact::rounded(5, 1, 10));
        self::assertSame(0, Exact::rounded(4, 1, 10));
        self::assertSame(2, Exact::rounded(15, 1, 10));
        self::assertSame(8000, Exact::rounded(PHP_INT_MAX, 1000, 1 << 60));
        self::assertSame(9_223, Exact::rounded(PHP_INT_MAX, 1000, 1_000_000_000_000_000_000));
        self::assertSame((1 << 60) - 1, Exact::rounded(999_999_999_999_999_999, 1 << 60, 1_000_000_000_000_000_000));
        self::assertSame(0, Exact::rounded(0, 1000, 7));
        self::assertSame(0, Exact::rounded(7, 0, 3));
    }

    /** @return array<string, array{string, int}> */
    public static function read(): array
    {
        return [
            'a fraction of a kibibyte' => ['1.5 KiB', 1536],
            'bytes without a unit' => ['512', 512],
            'bytes with their unit' => ['512 B', 512],
            'a gigabyte and a half' => ['1.5 GB', 1_500_000_000],
            'no space' => ['1.5GB', 1_500_000_000],
            'white space around and between' => [" \t10 kB \n", 10_000],
            'zeros first' => ['007 kB', 7000],
            'a tenth of a kibibyte' => ['0.1 KiB', 102],
            'half a byte up' => ['0.00048828125 KiB', 1],
            'just below half a byte' => ['0.000488281 KiB', 0],
            'a byte past an exabyte' => ['1.000000000000000001 EB', 1_000_000_000_000_000_001],
            'zeros at the end' => ['2.000000000000000000000000000000 GiB', 2 * self::GIB],
            'a whole byte with a point' => ['1.0 B', 1],
            'the most bytes' => ['9223372036854775807', PHP_INT_MAX],
            'the most bytes in exbibytes' => ['7.999999999999999999 EiB', PHP_INT_MAX],
            'the most bytes in exabytes' => ['9.223372036854775807 EB', PHP_INT_MAX],
            'zeros before the most' => ['0009223372036854775807', PHP_INT_MAX],
        ];
    }

    #[DataProvider('read')]
    public function testASizeIsANumberAndAUnitBySymbol(string $text, int $bytes): void
    {
        self::assertSame($bytes, Size::read($text));
    }

    /** @return array<string, array{string, Bare, Reason}> */
    public static function refused(): array
    {
        $refused = Bare::Refused;

        return [
            'too long' => [str_repeat(' ', 61) . '1 kB', $refused, Reason::TooLong],
            'empty' => ['', $refused, Reason::Empty],
            'white space alone' => [" \t\n\x0C\r", $refused, Reason::Empty],
            'a vertical tab is no white space' => ["\x0B", $refused, Reason::Number],
            'a sign' => ['-1 MB', $refused, Reason::Number],
            'a comma' => ['1,5 MB', $refused, Reason::Number],
            'two points' => ['1.5.2 MB', $refused, Reason::Number],
            'no digit before the point' => ['.5 MB', $refused, Reason::Number],
            'no digit after the point' => ['5. MB', $refused, Reason::Number],
            'a fullwidth digit' => ['１ kB', $refused, Reason::Number],
            'a unit alone' => ['GB', $refused, Reason::Number],
            'bytes that are no UTF-8' => ["1\xFF kB", $refused, Reason::Number],
            'nineteen places' => ['1.1111111111111111111 kB', $refused, Reason::Places],
            'a fraction of a byte' => ['1.5', $refused, Reason::PartialByte],
            'KB' => ['1 KB', $refused, Reason::Ambiguous],
            'a megabit' => ['1 Mb', $refused, Reason::Ambiguous],
            'kib' => ['1 kib', $refused, Reason::Ambiguous],
            'a small b' => ['1 b', $refused, Reason::Ambiguous],
            'a bare letter' => ['1 K', $refused, Reason::Ambiguous],
            'KB whatever a bare letter means' => ['1 KB', Bare::Binary, Reason::Ambiguous],
            'an exponent' => ['1e3 B', $refused, Reason::Unit],
            'bytes written out' => ['1 bytes', $refused, Reason::Unit],
            'a byte past the most' => ['9223372036854775808', $refused, Reason::TooLarge],
            'past 64 bits' => ['18446744073709551616', $refused, Reason::TooLarge],
            'a number of more digits' => ['99999999999999999999999 B', $refused, Reason::TooLarge],
            'eight exbibytes' => ['8 EiB', $refused, Reason::TooLarge],
            'a byte past the most in exabytes' => ['9.223372036854775808 EB', $refused, Reason::TooLarge],
            'many exbibytes' => ['999999999999999999 EiB', $refused, Reason::TooLarge],
            'a fraction past the most' => ['9223372036854775807.5 kB', $refused, Reason::TooLarge],
            'a bare e past the most' => ['8 E', Bare::Binary, Reason::TooLarge],
        ];
    }

    /** @return array<string, array{string, Bare, string}> */
    public static function misspelt(): array
    {
        return [
            'a letter too many' => ['10 MBB', Bare::Refused, 'MB'],
            'a zettabyte' => ['1 ZB', Bare::Refused, 'B'],
            'two letters, the one of two equally near they begin' => ['1 Ki', Bare::Binary, 'KiB'],
            'two letters cut short' => ['5 Gi', Bare::Refused, 'GiB'],
            'a no-break space after it' => ["1 kB\u{A0}", Bare::Refused, 'kB'],
            'a unit that is no UTF-8' => ["1 k\xFF", Bare::Refused, 'kB'],
        ];
    }

    #[DataProvider('misspelt')]
    public function testAUnitThatIsASlipOfASymbolIsRefusedWithIt(string $text, Bare $bare, string $meant): void
    {
        try {
            Size::read($text, $bare);
            self::fail("{$text} is read");
        } catch (UnitsError $error) {
            self::assertSame(
                [Reason::Unit, $meant, Reason::Unit->says() . "; did you mean `{$meant}`?"],
                [$error->reason(), $error->meant, $error->getMessage()],
            );
        }
    }

    #[DataProvider('refused')]
    public function testATextThatIsNoSizeIsRefusedSayingWhy(string $text, Bare $bare, Reason $reason): void
    {
        try {
            Size::read($text, $bare);
            self::fail("{$text} is read");
        } catch (UnitsError $error) {
            self::assertSame(
                [$reason, $reason->value, $reason->says(), null],
                [$error->reason(), $error->kind(), $error->getMessage(), $error->meant],
            );
        }
    }

    public function testABareLetterIsReadAsTheCallerSays(): void
    {
        foreach (['K', 'M', 'G', 'T', 'P', 'E'] as $at => $letter) {
            foreach ([$letter, strtolower($letter)] as $written) {
                self::assertSame(System::Decimal->units()[$at + 1]->bytes(), Size::read("1 {$written}", Bare::Decimal));
                self::assertSame(System::Binary->units()[$at + 1]->bytes(), Size::read("1 {$written}", Bare::Binary));
            }
        }
        self::assertSame(10 * self::GIB, Size::read('10g', Bare::Binary));
        self::assertSame(1_000_000_000, Size::read('1 GB', Bare::Binary));
        self::assertSame(self::GIB, Size::read('1 GiB', Bare::Decimal));
        self::assertNull(Bare::Refused->system());
    }

    public function testASizeWrittenReadsBackAsNearAsItsPlacesHold(): void
    {
        foreach ([0, 1, 999, 1000, 1023, 1024, 1536, 1_500_000_000, 1 << 40, PHP_INT_MAX - (1 << 50)] as $bytes) {
            foreach (System::cases() as $system) {
                $written = Written::of($bytes, $system, Places::of(3));
                $back = Size::read((string) $written);
                $near = intdiv($written->unit()->bytes(), 2000) + 1;
                self::assertLessThanOrEqual($near, abs($back - $bytes), (string) $written);
            }
        }
    }
}

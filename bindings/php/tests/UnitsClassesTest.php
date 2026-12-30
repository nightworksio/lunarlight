<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use ArgumentCountError;
use Closure;
use Lunarlight\Tests\Support\Tables;
use Lunarlight\Units\Bare;
use Lunarlight\Units\Duration;
use Lunarlight\Units\Places;
use Lunarlight\Units\Rate;
use Lunarlight\Units\Reason;
use Lunarlight\Units\Size;
use Lunarlight\Units\System;
use Lunarlight\Units\TimeError;
use Lunarlight\Units\TimeReason;
use Lunarlight\Units\TimeUnit;
use Lunarlight\Units\Unit;
use Lunarlight\Units\UnitsError;
use Lunarlight\Units\Written;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use ReflectionMethod;
use RuntimeException;
use Throwable;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Units\`, for what the vectors do not ask: the crate's tables, each
 * system's units, a written size's parts, what a refusal holds, what is refused before the crate is
 * asked, and that only the extension makes a value, which nothing changes.
 */
final class UnitsClassesTest extends TestCase
{
    public function testTheTablesAreTheCrates(): void
    {
        $tables = Tables::of('units');

        self::assertSame(
            [
                'KINDS' => array_map(
                    static fn(Reason $reason): array => [$reason->value, $reason->says()],
                    Reason::cases(),
                ),
                'MEANT' => UnitsError::meantSays('{meant}'),
                'MOST_BYTES' => (string) Size::MOST_BYTES,
                'MOST_FRACTION_DIGITS' => Size::MOST_FRACTION_DIGITS,
                'MOST_PLACES' => Places::MOST,
                'MOST_TEXT_BYTES' => Size::MOST_TEXT_BYTES,
                'PLACES' => Places::one()->count,
                'TIME' => [
                    'KINDS' => array_map(
                        static fn(TimeReason $reason): array => [$reason->value, $reason->says()],
                        TimeReason::cases(),
                    ),
                    'MOST_DECIMAL_BYTES' => Duration::MOST_DECIMAL_BYTES,
                    'MOST_MILLISECONDS' => Duration::MOST_MILLISECONDS,
                    'UNITS' => array_map(
                        static fn(TimeUnit $unit): array => [$unit->value, $unit->milliseconds()],
                        TimeUnit::cases(),
                    ),
                ],
                'UNITS' => array_map(
                    static fn(Unit $unit): array => [$unit->value, (string) $unit->bytes()],
                    Unit::cases(),
                ),
            ],
            $tables,
        );
    }

    public function testEachSystemSteps(): void
    {
        self::assertSame(1000, System::Decimal->step());
        self::assertSame(1024, System::Binary->step());
        self::assertSame(['B', 'kB', 'MB', 'GB', 'TB', 'PB', 'EB'], self::symbols(System::Decimal->units()));
        self::assertSame(['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB', 'EiB'], self::symbols(System::Binary->units()));
    }

    public function testAMethodOfACaseTakesNoArgument(): void
    {
        $calls = [
            [System::Decimal, 'step'],
            [System::Decimal, 'units'],
            [Unit::cases()[0], 'bytes'],
            [TimeUnit::Second, 'milliseconds'],
            [Reason::Empty, 'says'],
        ];
        foreach ($calls as [$case, $name]) {
            $method = $case::class . "::{$name}()";
            try {
                // Called as reflection calls it, which hands the argument on as any call does.
                new ReflectionMethod($case, $name)->invoke($case, 1);
                self::fail("{$method} took an argument");
            } catch (ArgumentCountError $refused) {
                self::assertSame("{$method} expects exactly 0 arguments, 1 given", $refused->getMessage());
            }
        }
    }

    public function testASizeIsWrittenInTheLargestUnitItFills(): void
    {
        $written = Written::of(1_500_000_000, System::Decimal);
        $places = Places::of(3);
        self::assertNotNull($places);
        $three = Written::of(1_050_000_000, System::Decimal, $places);
        $bytes = Written::of(512, System::Binary);

        self::assertSame([Unit::Gigabyte, 1, 1, 5, '1.5 GB'], [
            $written->unit,
            $written->places,
            $written->whole,
            $written->fraction,
            (string) $written,
        ]);
        self::assertSame([Unit::Gigabyte, 3, 1, 50, '1.050 GB'], [
            $three->unit,
            $three->places,
            $three->whole,
            $three->fraction,
            (string) $three,
        ]);
        self::assertSame([Unit::Byte, 0, 512, 0, '512 B'], [
            $bytes->unit,
            $bytes->places,
            $bytes->whole,
            $bytes->fraction,
            (string) $bytes,
        ]);
        self::assertSame('1.4 GiB', Size::write(1_500_000_000, System::Binary));
        self::assertSame('1.0 MB', Size::write(999_999, System::Decimal));
        self::assertSame('8 EiB', Size::write(Size::MOST_BYTES, System::Binary, Places::of(0)));
    }

    public function testPlacesAreFromNoneToTheMost(): void
    {
        self::assertSame(0, Places::of(0)?->count);
        self::assertSame(Places::MOST, Places::of(Places::MOST)?->count);
        self::assertNull(Places::of(Places::MOST + 1));
        self::assertNull(Places::of(-1));
    }

    public function testASizeIsReadToTheNearestByte(): void
    {
        self::assertSame(1_500_000_000, Size::read('1.5 GB'));
        self::assertSame(1_610_612_736, Size::read('1.5 GiB'));
        self::assertSame(4096, Size::read('4096'));
        self::assertSame(10_737_418_240, Size::read('10G', Bare::Binary));
        self::assertSame(10_000_000_000, Size::read('10G', Bare::Decimal));
        self::assertSame(Size::MOST_BYTES, Size::read('9223372036854775807 B'));
    }

    public function testALengthOfTimeIsReadAndWrittenInItsLargestWholeUnit(): void
    {
        self::assertSame(1_800_000, Duration::read('30m'));
        self::assertSame(1_800_000, Duration::read(' 30 m '));
        self::assertSame('90m', Duration::write(5_400_000));
        self::assertSame('2d', Duration::write(172_800_000));
        self::assertSame('1500ms', Duration::write(1500));
        self::assertSame('0s', Duration::write(0));
        self::assertSame('9007199254740991ms', Duration::write(Duration::MOST_MILLISECONDS));
        $past = self::thrown(static fn(): string => Duration::write(Duration::MOST_MILLISECONDS + 1));
        self::assertInstanceOf(ValueError::class, $past);
        self::assertSame('9007199254740992 is no length this writes', $past->getMessage());
        self::assertSame('2500500000', Duration::decimal('2500.5', TimeUnit::Millisecond));
        self::assertSame('1', Duration::decimal('1e-10', TimeUnit::Second));
        self::assertSame('90000000000', Duration::decimal('1.5', TimeUnit::Minute));
        self::assertNull(Duration::decimal('-1', TimeUnit::Second));
        $most = str_repeat('0', Duration::MOST_DECIMAL_BYTES - 1) . '1';
        self::assertSame('1000000', Duration::decimal($most, TimeUnit::Millisecond));
        self::assertNull(Duration::decimal('0' . $most, TimeUnit::Millisecond));
    }

    public function testARateIsReadAsItIsWrittenAndComparedByWhatItAllows(): void
    {
        $rate = Rate::read('120/m');

        self::assertSame([120, TimeUnit::Minute, '120/m'], [$rate->count, $rate->per, (string) $rate]);
        self::assertTrue(Rate::read('3/s')->exceeds($rate));
        self::assertFalse(Rate::read('2/s')->exceeds($rate));
        self::assertSame('4294967295/w', (string) Rate::read(' 4294967295 / w '));
    }

    /** @return array<string, array{Closure(): mixed, Reason, ?Unit}> */
    public static function sizeRefusals(): array
    {
        return [
            'an empty text' => [static fn(): int => Size::read(' '), Reason::Empty, null],
            'a text a byte too long' => [static fn(): int => Size::read(str_repeat('1', 65)), Reason::TooLong, null],
            'a comma for a point' => [static fn(): int => Size::read('1,5 GB'), Reason::Number, null],
            'nineteen places' => [
                static fn(): int => Size::read('1.' . str_repeat('1', 19) . ' GB'),
                Reason::Places,
                null,
            ],
            'a fraction of a byte' => [static fn(): int => Size::read('1.5 B'), Reason::PartialByte, null],
            'a slip of a symbol' => [static fn(): int => Size::read('10 MBB'), Reason::Unit, Unit::Megabyte],
            'the start of a symbol' => [static fn(): int => Size::read('1 Ki'), Reason::Unit, Unit::Kibibyte],
            'a unit near none' => [static fn(): int => Size::read('1 parsecs'), Reason::Unit, null],
            'a symbol in another case' => [static fn(): int => Size::read('1.5 KB'), Reason::Ambiguous, null],
            'a bare letter' => [static fn(): int => Size::read('10G'), Reason::Ambiguous, null],
            'more than the most' => [static fn(): int => Size::read('9223372036854775808'), Reason::TooLarge, null],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('sizeRefusals')]
    public function testARefusedSizeSaysItsReasonAndTheUnitItMeant(Closure $refused, Reason $reason, ?Unit $meant): void
    {
        $error = self::thrown($refused);

        self::assertInstanceOf(UnitsError::class, $error);
        self::assertSame($reason, $error->reason);
        self::assertSame($reason, $error->reason());
        self::assertSame($reason->value, $error->kind());
        self::assertSame($meant, $error->meant);
        $says = $meant === null ? $reason->says() : $reason->says() . UnitsError::meantSays($meant->value);
        self::assertSame($says, $error->getMessage());
        self::assertSame(self::said('units.size.' . $reason->value, $meant?->value), $error->said());
        self::assertSame(RuntimeException::class, get_parent_class($error));
    }

    /** @return array<string, array{Closure(): mixed, TimeReason, ?TimeUnit}> */
    public static function timeRefusals(): array
    {
        return [
            'an empty text' => [static fn(): int => Duration::read(''), TimeReason::Empty, null],
            'a text a byte too long' => [
                static fn(): int => Duration::read(str_repeat('1', 64) . 's'),
                TimeReason::TooLong,
                null,
            ],
            'a fraction' => [static fn(): int => Duration::read('1.5h'), TimeReason::Number, null],
            'no unit' => [static fn(): int => Duration::read('30'), TimeReason::Unit, null],
            'a slip of a symbol' => [static fn(): int => Duration::read('5hh'), TimeReason::Unit, TimeUnit::Hour],
            'a symbol in another case' => [static fn(): int => Duration::read('30M'), TimeReason::Ambiguous, null],
            'more than the most' => [
                static fn(): int => Duration::read('9007199254740992ms'),
                TimeReason::TooLarge,
                null,
            ],
            'a rate with no slash' => [static fn(): Rate => Rate::read('5 m'), TimeReason::Rate, null],
            'a rate of none' => [static fn(): Rate => Rate::read('0/m'), TimeReason::Zero, null],
            'a rate past 32 bits' => [static fn(): Rate => Rate::read('4294967296/s'), TimeReason::TooMany, null],
        ];
    }

    /** @param Closure(): mixed $refused */
    #[DataProvider('timeRefusals')]
    public function testARefusedLengthSaysItsReasonAndTheUnitItMeant(
        Closure $refused,
        TimeReason $reason,
        ?TimeUnit $meant,
    ): void {
        $error = self::thrown($refused);

        self::assertInstanceOf(TimeError::class, $error);
        self::assertSame($reason, $error->reason);
        self::assertSame($reason, $error->reason());
        self::assertSame($reason->value, $error->kind());
        self::assertSame($meant, $error->meant);
        $says = $meant === null ? $reason->says() : $reason->says() . UnitsError::meantSays($meant->value);
        self::assertSame($says, $error->getMessage());
        self::assertSame(self::said('units.time.' . $reason->value, $meant?->value), $error->said());
        self::assertSame(RuntimeException::class, get_parent_class($error));
    }

    public function testACountBelowZeroIsRefusedBeforeTheCrateIsAsked(): void
    {
        $refusals = [
            'a size in bytes is a count from 0, not -1' => static fn(): string => Size::write(-1, System::Decimal),
            'a size in bytes is a count from 0, not -2' => static fn(): Written => Written::of(-2, System::Binary),
            'a length of time in milliseconds is a count from 0, not -3' => static fn(): string => Duration::write(-3),
        ];
        foreach ($refusals as $message => $refused) {
            $error = self::thrown($refused);
            self::assertInstanceOf(ValueError::class, $error);
            self::assertSame($message, $error->getMessage());
        }
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        foreach ([Places::class, Written::class, Rate::class, UnitsError::class, TimeError::class] as $class) {
            $scope = self::class;
            self::assertSame("Call to private {$class}::__construct() from scope {$scope}", self::made($class));
        }
    }

    public function testAValueIsReadOnlyAndHoldsNothingElse(): void
    {
        $values = [
            [Places::one(), 'count'],
            [Written::of(1, System::Decimal), 'unit'],
            [Rate::read('5/m'), 'per'],
        ];
        foreach ($values as [$value, $property]) {
            $class = $value::class;
            self::assertSame('No setter available for this property.', self::written($value, $property));
            self::assertSame("Cannot create dynamic property {$class}::\$more", self::written($value, 'more'));
            $serialised = static function () use ($value): void {
                serialize($value);
            };
            self::assertSame("Serialization of '{$class}' is not allowed", self::thrown($serialised)->getMessage());
        }
    }

    /**
     * The symbols of `units`, in their order.
     *
     * @param list<Unit> $units
     * @return list<string>
     */
    private static function symbols(array $units): array
    {
        return array_map(static fn(Unit $unit): string => $unit->value, $units);
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        return self::thrown(static function () use ($class): void {
            new $class();
        })->getMessage();
    }

    /** What writing `property` of `value` throws, by its message. */
    private static function written(object $value, string $property): string
    {
        return self::thrown(static function () use ($value, $property): void {
            // @phpstan-ignore property.dynamicName (each value's own property, written on purpose, to be refused)
            $value->{$property} = 1;
        })->getMessage();
    }

    /** What `call` throws. */
    private static function thrown(Closure $call): Throwable
    {
        try {
            $call();
        } catch (Throwable $refused) {
            return $refused;
        }
        self::fail('nothing was refused');
    }

    /** A text a parser reads that is no UTF-8 is refused before it is read, as no size or length is one. */
    public function testATextThatIsNoUtf8IsNoSizeAndNoLength(): void
    {
        foreach ([
            static fn(): mixed => Size::read("\xff GB"),
            static fn(): mixed => Duration::read("\xff s"),
            static fn(): mixed => Duration::decimal("\xff", TimeUnit::Second),
            static fn(): mixed => Rate::read("1/\xff"),
        ] as $read) {
            self::assertInstanceOf(TypeError::class, self::thrown($read));
        }
    }

    /**
     * What a refusal says of `id` by the message's id, within the one that says the symbol it most
     * likely meant where there is one.
     *
     * @return array{id: string, arguments: array<string, mixed>}
     */
    private static function said(string $id, ?string $symbol): array
    {
        $said = ['id' => $id, 'arguments' => []];

        return $symbol === null
            ? $said
            : ['id' => 'units.meant', 'arguments' => ['what' => $said, 'symbol' => $symbol]];
    }
}

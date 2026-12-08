<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Tests;

use ArrayObject;
use DateTimeImmutable;
use Lunarlight\Redact\Alike;
use Lunarlight\Redact\Difference;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class AlikeTest extends TestCase
{
    public function testADifferenceSaysWhereInWordsAndNeverWhat(): void
    {
        $difference = new Alike()->difference(['a' => '{"b":"secret"}'], (object) ['a' => '{"b":"other"}']);
        self::assertSame('/a', $difference?->pointer());
        self::assertSame('the values differ at "/a", in the JSON it holds at "/b"', (string) $difference);
        self::assertSame('', new Difference([])->pointer());
        self::assertSame('', (string) new Difference([]));
    }

    public function testEachShapeIsHeldToItsShapeAndOnlyWhereAskedFor(): void
    {
        $uuid = '3f2b8c1e-9a4d-4f6b-8e2a-1c5d7e9f0a3b';
        $other = 'a1b2c3d4-e5f6-4a7b-8c9d-0e1f2a3b4c5d';
        self::assertNull(new Alike()->difference($uuid, $other));
        self::assertSame([''], Alike::exact()->difference($uuid, $other)?->pointers);
        self::assertNull(Alike::exact()->uuids()->difference($uuid, $other));
        self::assertNull(Alike::exact()->hex(0)->difference('', ''));
        self::assertNull(Alike::exact()->hex(2)->difference('ab', 'cd'));
        self::assertSame([''], Alike::exact()->hex(2)->difference('ab', 'cx')?->pointers);
        $moment = '2026-10-24T05:12:33Z';
        self::assertNull(Alike::exact()->moments()->difference($moment, '2026-10-24T05:12:34Z'));
        self::assertSame([''], Alike::exact()->difference($moment, '2026-10-24T05:12:34Z')?->pointers);
    }

    /** @return iterable<string, array{string, bool}> */
    public static function moments(): iterable
    {
        foreach ([
            '2000-02-29T00:00:00Z', '2024-04-30T00:00:00z', '2024-12-31t00:00:00-01:00', '2024-01-01T23:59:60.5+23:59',
        ] as $moment) {
            yield $moment => [$moment, true];
        }
        foreach ([
            '1900-02-29T00:00:00Z', '2023-02-29T00:00:00Z', '2024-04-31T00:00:00Z', '2024-13-01T00:00:00Z',
            '2024-00-01T00:00:00Z', '2024-01-00T00:00:00Z', '2024-01-01T24:00:00Z', '2024-01-01T00:60:00Z',
            '2024-01-01T00:00:61Z', '2024-01-01T00:00:00+24:00', '2024-01-01T00:00:00+00:60',
            '2024-01-01T00:00:00.Z', '2024-01-01 00:00:00Z', "2024-01-01T00:00:00Z\n",
        ] as $moment) {
            yield $moment => [$moment, false];
        }
    }

    #[DataProvider('moments')]
    public function testAMomentIsOneOnTheCalendarAndTheClock(string $moment, bool $is): void
    {
        $difference = Alike::exact()->moments()->difference('2024-02-29T23:59:60.5+23:59', $moment);
        self::assertSame($is ? null : [''], $difference?->pointers);
    }

    public function testATextHoldsADocumentOnlyWhereTheRustCrateReadsOne(): void
    {
        $deep = static fn(int $depth): string => str_repeat('[', $depth) . str_repeat(']', $depth);
        $alike = new Alike();
        self::assertNull($alike->difference($deep(127), $deep(127) . ' '));
        self::assertSame([''], $alike->difference($deep(128), $deep(128) . ' ')?->pointers);
        self::assertSame([''], $alike->difference('[1e999]', '[1e999 ]')?->pointers);
        self::assertSame([''], $alike->difference('["\ud800"]', '["\ud800" ]')?->pointers);
        self::assertSame([''], $alike->difference('[1', '[1 ')?->pointers);
        self::assertSame([''], $alike->difference('"a"', '"b"')?->pointers);
        self::assertSame(['', '/a/0'], $alike->difference('{"a":[1]}', '{"a":[2]}')?->pointers);
    }

    public function testValuesOfOtherKindsDifferAndEqualOnesDoNot(): void
    {
        $alike = new Alike();
        self::assertSame([''], $alike->difference([1], (object) ['0' => 1])?->pointers);
        self::assertSame(['/0'], $alike->difference((object) ['0' => 1], (object) ['0' => 2])?->pointers);
        self::assertNull($alike->difference(['a' => []], ['a' => []]));
        self::assertNull($alike->difference(true, true));
        self::assertNull($alike->difference(0, -0.0));
        self::assertNull($alike->difference(1, 1.0));
        self::assertSame([''], $alike->difference(1, 2)?->pointers);
        self::assertSame([''], $alike->difference(1, '1')?->pointers);
        self::assertSame([''], $alike->difference(1.5, 2)?->pointers);
    }

    public function testNamesAreInTheOrderOfTheirBytes(): void
    {
        $held = (object) ["\u{10000}" => 1, "\u{FFFF}" => 1, 'z' => 1, 'é' => 1];
        $taken = (object) ["\u{10000}" => 2, "\u{FFFF}" => 2, 'z' => 2, 'é' => 2];
        self::assertSame(['/z'], new Alike()->difference($held, $taken)?->pointers);
    }

    /** A value that is no JSON the extension reads is compared all the same. */
    public function testWhatIsNoJsonIsComparedAllTheSame(): void
    {
        $alike = new Alike();
        self::assertNull($alike->difference(["\xFF"], ["\xFF"]));
        self::assertSame(['/0'], $alike->difference(["\xFF"], ["\xFE"])?->pointers);
        self::assertSame(['/a'], $alike->difference((object) ['a' => INF], (object) ['a' => -INF])?->pointers);
        self::assertNull($alike->difference(["\xFF" => 1], ["\xFF" => 1]));
        $date = new DateTimeImmutable('@0');
        self::assertNull($alike->difference([$date], [$date]));
        self::assertSame([''], $alike->difference(new ArrayObject(), new ArrayObject())?->pointers);
        $deep = static function (int $depth, mixed $at): array {
            $value = [$at];
            for ($level = 1; $level < $depth; ++$level) {
                $value = [$value];
            }

            return $value;
        };
        self::assertNull($alike->difference($deep(128, 1), $deep(128, 1)));
        self::assertNull($alike->difference($deep(129, 1), $deep(129, 1.0)));
        self::assertSame(
            ['/' . implode('/', array_fill(0, 129, '0'))],
            $alike->difference($deep(129, 1), $deep(129, 2))?->pointers,
        );
    }
}

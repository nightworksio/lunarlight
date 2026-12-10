<?php

declare(strict_types=1);

namespace Lunarlight\Cbor\Tests;

use InvalidArgumentException;
use Lunarlight\Cbor\CborError;
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Limits;
use Lunarlight\Cbor\Reason;
use Lunarlight\Cbor\Shape;
use PHPUnit\Framework\TestCase;

/** What the vectors do not ask: each item read as what it is and as nothing else, and the bounds set. */
final class DocumentTest extends TestCase
{
    public function testEachItemAnswersAsWhatItIsAndAsNothingElse(): void
    {
        // [1, h'02', "c", false, null, [], {}]
        $items = Document::read((string) hex2bin('870141026163f4f680a0'))->root()->array() ?? [];
        self::assertCount(7, $items);
        [$one, $two, $c, $no, $nothing, $empty, $none] = $items;
        self::assertSame(1, $one->integer()?->toInt());
        self::assertSame("\x02", $two->bytes());
        self::assertSame('c', $c->text());
        self::assertFalse($no->boolean());
        self::assertTrue($nothing->isNull());
        self::assertSame([], $empty->array());
        self::assertCount(0, $none->map() ?? [1]);
        foreach ($items as $item) {
            $answers = [
                $item->integer() !== null,
                $item->bytes() !== null,
                $item->text() !== null,
                $item->array() !== null,
                $item->map() !== null,
                $item->boolean() !== null,
                $item->isNull(),
            ];
            self::assertCount(1, array_filter($answers), $item->shape()->name);
        }
        self::assertSame("\x61\x63", $c->raw());
        self::assertSame(Shape::Text, $c->shape());
    }

    public function testAMapIsLookedUpByAnIntegerOrATextKey(): void
    {
        // {1: 2, 3: -7, -1: 1, "fmt": "none"}
        $map = Document::read((string) hex2bin('a401020326200163666d74646e6f6e65'))->root()->map();
        self::assertNotNull($map);
        self::assertCount(4, $map);
        self::assertSame(2, $map->integer(1)?->integer()?->toInt());
        self::assertSame(-7, $map->integer(3)?->integer()?->toInt());
        self::assertSame(1, $map->integer(-1)?->integer()?->toInt());
        self::assertNull($map->integer(2));
        self::assertSame('none', $map->text('fmt')?->text());
        self::assertNull($map->text('attStmt'));
    }

    public function testAnIntegerIsAnIntWhereOneHoldsIt(): void
    {
        $integer = static fn(string $hex): ?int => Document::read((string) hex2bin($hex))->root()->integer()?->toInt();
        self::assertSame(PHP_INT_MIN, $integer('3b7fffffffffffffff'));
        self::assertNull($integer('3b8000000000000000'));
        self::assertSame(PHP_INT_MAX, $integer('1b7fffffffffffffff'));
        self::assertNull($integer('1b8000000000000000'));
        self::assertSame(-1, $integer('20'));
        $below = Document::read((string) hex2bin('3bffffffffffffffff'))->root()->integer();
        self::assertTrue($below?->isNegative());
        self::assertSame('-18446744073709551616', (string) $below);
        self::assertFalse(Document::read("\x00")->root()->integer()?->isNegative());
        self::assertSame('0', (string) Document::read("\x00")->root()->integer());
        self::assertSame('1000000000', (string) Document::read((string) hex2bin('1a3b9aca00'))->root()->integer());
    }

    public function testTheLimitsAreTheReadersOwnAndEachIsSetAlone(): void
    {
        $limits = new Limits();
        self::assertSame([65_536, 16, 4096], [$limits->mostBytes(), $limits->mostDepth(), $limits->mostItems()]);
        $set = $limits->bytes(1)->depth(2)->items(3);
        self::assertSame([1, 2, 3], [$set->mostBytes(), $set->mostDepth(), $set->mostItems()]);
        self::assertSame(65_536, $limits->depth(4)->items(5)->mostBytes());
        $this->expectException(InvalidArgumentException::class);
        $limits->items(-1);
    }

    public function testARefusalSaysWhyAndWhereAndNothingOfTheBytes(): void
    {
        try {
            Document::read((string) hex2bin('a202000100'));
            self::fail('read');
        } catch (CborError $refused) {
            self::assertSame(Reason::Unsorted, $refused->reason());
            self::assertSame('unsorted', $refused->kind());
            self::assertSame(3, $refused->at);
            self::assertSame("a map's key is written before the key it follows, at byte 3", $refused->getMessage());
        }
        try {
            Document::read("\x00\x00", new Limits(1));
            self::fail('read');
        } catch (CborError $refused) {
            self::assertNull($refused->at);
            self::assertSame('the CBOR is longer than is read', $refused->getMessage());
        }
    }
}

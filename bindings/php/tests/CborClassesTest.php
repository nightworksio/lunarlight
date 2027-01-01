<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Error;
use InvalidArgumentException;
use Lunarlight\Cbor\CborError;
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Item;
use Lunarlight\Cbor\Limits;
use Lunarlight\Cbor\Reason;
use Lunarlight\Cbor\Shape;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\TestCase;
use ReflectionClass;
use ValueError;

/**
 * `Document`, `Item`, `Entries`, `Integer`, `Limits` and `CborError` of `Lunarlight\Cbor\`, for
 * what the vectors do not ask: each item read as what it is and as nothing else, the keys of a map
 * looked up, the bounds set, and a refusal that says why and where and nothing of the bytes.
 */
final class CborClassesTest extends TestCase
{
    public function testEachItemAnswersAsWhatItIsAndAsNothingElse(): void
    {
        // [1, h'02', "c", false, null, [], {}]
        $items = Document::read(self::bytes('870141026163f4f680a0'))->root()->array() ?? [];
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
        self::assertSame(
            [Shape::Integer, Shape::Bytes, Shape::Text, Shape::Bool, Shape::Null, Shape::Array, Shape::Map],
            array_map(static fn(Item $item): Shape => $item->shape(), $items),
        );
        self::assertSame("\x61\x63", $c->raw());
    }

    public function testAMapIsLookedUpByAnIntegerOrATextKey(): void
    {
        // {1: 2, 3: -7, -1: 1, "fmt": "none"}
        $map = Document::read(self::bytes('a401020326200163666d74646e6f6e65'))->root()->map();
        self::assertNotNull($map);
        self::assertCount(4, $map);
        self::assertSame(2, $map->integer(1)?->integer()?->toInt());
        self::assertSame(-7, $map->integer(3)?->integer()?->toInt());
        self::assertSame(1, $map->integer(-1)?->integer()?->toInt());
        self::assertNull($map->integer(2));
        self::assertSame('none', $map->text('fmt')?->text());
        self::assertNull($map->text('attStmt'));
        self::assertNull($map->text('n'));
        [$key, $value] = $map->pairs()[3];
        self::assertSame(['fmt', 'none'], [$key->text(), $value->text()]);
    }

    public function testAnIntegerIsAnIntWhereOneHoldsIt(): void
    {
        $integer = static fn(string $hex): ?int => Document::read(self::bytes($hex))->root()->integer()?->toInt();
        self::assertSame(PHP_INT_MIN, $integer('3b7fffffffffffffff'));
        self::assertNull($integer('3b8000000000000000'));
        self::assertSame(PHP_INT_MAX, $integer('1b7fffffffffffffff'));
        self::assertNull($integer('1b8000000000000000'));
        self::assertSame(-1, $integer('20'));
        $below = Document::read(self::bytes('3bffffffffffffffff'))->root()->integer();
        self::assertTrue($below?->isNegative());
        self::assertSame('-18446744073709551616', (string) $below);
        self::assertFalse(Document::read("\x00")->root()->integer()?->isNegative());
        self::assertSame('0', (string) Document::read("\x00")->root()->integer());
        $above = Document::read(self::bytes('1bffffffffffffffff'))->root()->integer();
        self::assertSame('18446744073709551615', (string) $above);
    }

    public function testAPrefixKeepsOnlyItsOwnBytes(): void
    {
        $document = Document::readPrefix(self::bytes('820102ff00'));
        self::assertSame(3, $document->length());
        self::assertSame(self::bytes('820102'), $document->root()->raw());
        self::assertSame(self::bytes('02'), ($document->root()->array() ?? [])[1]->raw());
    }

    public function testAnItemOutlivesTheDocumentItWasReadFrom(): void
    {
        $item = Document::read(self::bytes('81a1616b6176'))->root();
        $entries = ($item->array() ?? [])[0]->map();
        unset($item);
        self::assertSame('v', $entries?->text('k')?->text());
    }

    public function testTheLimitsAreTheCratesAndEachIsSetAlone(): void
    {
        $limits = new Limits();
        self::assertSame(
            Tables::of('cbor')['LIMITS'] ?? null,
            ['bytes' => $limits->mostBytes(), 'depth' => $limits->mostDepth(), 'items' => $limits->mostItems()],
        );
        self::assertSame(
            [Limits::MOST_BYTES, Limits::MOST_DEPTH, Limits::MOST_ITEMS],
            [$limits->mostBytes(), $limits->mostDepth(), $limits->mostItems()],
        );
        $set = $limits->bytes(1)->depth(2)->items(3);
        self::assertSame([1, 2, 3], [$set->mostBytes(), $set->mostDepth(), $set->mostItems()]);
        self::assertSame(65_536, $limits->depth(4)->items(5)->mostBytes());
        $made = new Limits(items: 7, bytes: 9);
        self::assertSame([9, 16, 7], [$made->mostBytes(), $made->mostDepth(), $made->mostItems()]);
        self::assertSame(2, new Limits(depth: 2)->mostDepth());
    }

    public function testABoundBelowZeroIsRefused(): void
    {
        $limits = new Limits();
        foreach ([
            static fn(): Limits => $limits->bytes(-1),
            static fn(): Limits => $limits->depth(-1),
            static fn(): Limits => $limits->items(-1),
            static fn(): Limits => new Limits(-1),
            static fn(): Limits => new Limits(depth: -1),
            static fn(): Limits => new Limits(items: -1),
        ] as $refused) {
            try {
                $refused();
                self::fail('a bound below zero was taken');
            } catch (ValueError $error) {
                self::assertSame('a limit is a count from 0, not -1', $error->getMessage());
            }
        }
    }

    public function testEachReasonHasTheCratesNameAndWords(): void
    {
        self::assertSame(
            Tables::of('cbor')['KINDS'] ?? null,
            array_map(static fn(Reason $reason): array => [$reason->value, $reason->says()], Reason::cases()),
        );
        self::assertSame(
            ['Integer', 'Bytes', 'Text', 'Array', 'Map', 'Bool', 'Null'],
            array_map(static fn(Shape $shape): string => $shape->name, Shape::cases()),
        );
    }

    public function testARefusalSaysWhyAndWhereAndNothingOfTheBytes(): void
    {
        try {
            Document::read(self::bytes('a202000100'));
            self::fail('read');
        } catch (CborError $refused) {
            self::assertSame(Reason::Unsorted, $refused->reason());
            self::assertSame(Reason::Unsorted, $refused->reason);
            self::assertSame('unsorted', $refused->kind());
            self::assertSame(3, $refused->at);
            self::assertSame("a map's key is written before the key it follows, at byte 3", $refused->getMessage());
            self::assertSame(
                [
                    'id' => 'said.joined.at_byte',
                    'arguments' => ['what' => ['id' => 'cbor.unsorted', 'arguments' => []], 'at' => 3],
                ],
                $refused->said(),
            );
            self::assertSame(InvalidArgumentException::class, get_parent_class($refused));
        }
        try {
            Document::read("\x00\x00", new Limits(1));
            self::fail('read');
        } catch (CborError $refused) {
            self::assertNull($refused->at);
            self::assertSame(Reason::TooLong, $refused->reason);
            self::assertSame(1, $refused->most);
            self::assertSame('the CBOR is longer than is read, which is 1 byte', $refused->getMessage());
            self::assertSame(
                [
                    'id' => 'cbor.part.bytes',
                    'arguments' => ['what' => ['id' => 'cbor.too_long', 'arguments' => []], 'most' => 1],
                ],
                $refused->said(),
            );
        }
        try {
            Document::read("\x00\x00");
            self::fail('read');
        } catch (CborError $refused) {
            self::assertSame(['trailing', 1, null], [$refused->kind(), $refused->at, $refused->most]);
        }
    }

    public function testOnlyTheExtensionMakesARefusal(): void
    {
        $this->expectException(Error::class);
        $this->expectExceptionMessage('Call to private Lunarlight\\Cbor\\CborError::__construct()');
        // @phpstan-ignore new.privateConstructor (made from outside on purpose, to be refused)
        new CborError();
    }

    public function testNoObjectOfItsIsSerialisedOrShowsItsBytes(): void
    {
        $document = Document::read(self::bytes('a1616b6576616c7565'));
        foreach ([$document, $document->root(), $document->root()->map()] as $object) {
            self::assertNotNull($object);
            self::assertSame([], get_object_vars($object));
            self::assertStringNotContainsString('value', print_r($object, true));
            self::assertTrue(new ReflectionClass($object)->isFinal());
        }
    }

    private static function bytes(string $hex): string
    {
        $bytes = hex2bin($hex);
        self::assertIsString($bytes);

        return $bytes;
    }
}

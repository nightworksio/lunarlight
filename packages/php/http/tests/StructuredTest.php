<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\Bare;
use Lunarlight\Http\InnerList;
use Lunarlight\Http\Item;
use Lunarlight\Http\Structured;
use Lunarlight\Http\StructuredError;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

/**
 * What a structured field's dictionary takes at the edges of each of its kinds, and the byte a
 * refusal names where spaces stand after the field.
 */
final class StructuredTest extends TestCase
{
    /** @return iterable<string, array{string, Bare}> */
    public static function read(): iterable
    {
        yield 'a tilde in a string' => ['a="~"', new Bare('string', '~')];
        yield 'printable bytes and a hex pair in a display string' => ['a=%" ~ab%41c"', new Bare('display', ' ~abAc')];
        yield 'bytes with their padding' => ['a=:aGk=:', new Bare('bytes', 'hi')];
        yield 'bytes without it' => ['a=:aGk:', new Bare('bytes', 'hi')];
        yield 'bytes whose last bits are not zero' => ['a=:aGl:', new Bare('bytes', 'hi')];
        yield 'a last group of two symbols and two pads' => ['a=:aG==:', new Bare('bytes', 'h')];
        yield 'two whole groups' => ['a=:aGlhaGlh:', new Bare('bytes', 'hiahia')];
        yield 'no bytes' => ['a=::', new Bare('bytes', '')];
        yield 'a key that starts with the last letter' => ['z=1', new Bare('integer', 1)];
    }

    #[DataProvider('read')]
    public function testAMemberIsReadToTheEdgesOfItsKind(string $field, Bare $bare): void
    {
        [$item] = array_values(Structured::dictionary($field));
        self::assertInstanceOf(Item::class, $item);
        self::assertSame(
            [$bare->kind, $bare->value(), []],
            [$item->bare->kind, $item->bare->value(), $item->parameters],
        );
    }

    public function testADictionaryOfSpacesAloneHasNoMembers(): void
    {
        self::assertSame([], Structured::dictionary(''));
        self::assertSame([], Structured::dictionary('   '));
        self::assertSame(
            ['a' => ['boolean', true], 'b' => ['integer', 2]],
            array_map(
                static fn(Item|InnerList $item): array => $item instanceof Item
                    ? [$item->bare->kind, $item->bare->value()]
                    : [],
                Structured::dictionary('  a, b=2  '),
            ),
        );
    }

    /** @return iterable<string, array{string, int}> */
    public static function refused(): iterable
    {
        yield 'a string the spaces after the field would close' => ['a="x  ', 4];
        yield 'an inner list the spaces after the field would close' => ['a=(  ', 3];
        yield 'a hex digit at the end, before spaces' => ['a=%"%4  ', 6];
        yield 'a hex digit at the very end' => ['a=%"%4', 6];
        yield 'a hex digit in upper case' => ['a=%"%4A"', 7];
        yield 'a minus alone' => ['a=-', 3];
        yield 'a minus before a letter' => ['a=-x', 3];
        yield 'a last group of one symbol and three pads' => ['a=:aGlha===:', 12];
        yield 'padding before the last group' => ['a=:aG==aGk=:', 12];
        yield 'a key in upper case' => ['A=1', 0];
    }

    #[DataProvider('refused')]
    public function testAFieldIsRefusedAtTheByteWithinItsSpaces(string $field, int $at): void
    {
        try {
            Structured::dictionary($field);
            self::fail('the field is read');
        } catch (StructuredError $error) {
            self::assertSame($at, $error->at);
        }
    }
}

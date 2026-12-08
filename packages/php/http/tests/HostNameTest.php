<?php

declare(strict_types=1);

namespace Lunarlight\Http\Tests;

use Lunarlight\Http\HostName;
use Lunarlight\Http\HostNameError;
use Lunarlight\Http\HostNameFault;
use PHPUnit\Framework\TestCase;

final class HostNameTest extends TestCase
{
    public function testANameIsKeptAsWrittenAndComparedFolded(): void
    {
        $name = HostName::of('API.Example.');
        self::assertSame(
            ['API.Example.', true, ['API', 'Example'], 'api.example'],
            [(string) $name, $name->rooted(), $name->labels(), $name->folded()],
        );
        self::assertTrue($name->same(HostName::of('api.example')));
        self::assertFalse($name->same(HostName::of('api.example.org')));
        self::assertFalse(HostName::of('localhost')->rooted());
        self::assertTrue(HostName::is(str_repeat('a.', 126) . 'a.'));
        self::assertFalse(HostName::is('10.1'));
    }

    public function testAFaultIsNamedWhereItIs(): void
    {
        foreach ([
            ['', HostNameFault::Empty, 0],
            ['.', HostNameFault::Empty, 0],
            [str_repeat('a.', 126) . 'ab', HostNameFault::TooLong, 253],
            ['a..b', HostNameFault::EmptyLabel, 2],
            ['a.-b', HostNameFault::Hyphen, 2],
            ['a.b-', HostNameFault::Hyphen, 3],
            ['a.b_c', HostNameFault::Character, 3],
            [str_repeat('a', 64), HostNameFault::LabelTooLong, 63],
            [str_repeat('a', 63) . '_', HostNameFault::LabelTooLong, 63],
            [str_repeat('a', 62) . '_', HostNameFault::Character, 62],
            ['a.' . str_repeat('a', 63) . '-', HostNameFault::LabelTooLong, 65],
            ['api.0x7f', HostNameFault::Numeric, 4],
            ['api.0X', HostNameFault::Numeric, 4],
        ] as [$text, $fault, $at]) {
            try {
                HostName::of($text);
                self::fail("{$text} was taken");
            } catch (HostNameError $error) {
                self::assertSame([$fault, $fault->value, $at], [$error->fault, $error->kind, $error->at], $text);
                self::assertSame("{$fault->says()}, at byte {$at}", $error->getMessage());
            }
        }
        self::assertSame('the host name ends in a number, which is read as an address', HostNameFault::Numeric->says());
    }
}

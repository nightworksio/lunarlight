<?php

declare(strict_types=1);

namespace Lunarlight\Json\Tests;

use Lunarlight\Json\NewValue;
use PHPUnit\Framework\TestCase;

final class NewValueTest extends TestCase
{
    public function testAValueIsWrittenCompactAndADumpShowsItsKindAlone(): void
    {
        $value = NewValue::object([
            ['b', NewValue::array([NewValue::string("x\n"), NewValue::number('1')])],
            ['a', NewValue::raw('{"c": null}')],
            ['t', NewValue::bool(true)],
            ['n', NewValue::null()],
        ]);
        self::assertSame('{"b":["x\n",1],"a":{"c": null},"t":true,"n":null}', $value->compact());
        self::assertSame(['kind' => 'string'], NewValue::string('s3cr3t')->__debugInfo());
        self::assertStringNotContainsString('s3cr3t', var_export(NewValue::string('s3cr3t'), true));
        self::assertSame('false', NewValue::bool(false)->compact());
        self::assertSame('[[],{},[{"":[]}],{"a":1,"a":[2,3]}]', NewValue::array([
            NewValue::array([]),
            NewValue::object([]),
            NewValue::array([NewValue::object([['', NewValue::array([])]])]),
            NewValue::object([
                ['a', NewValue::number('1')],
                ['a', NewValue::array([NewValue::number('2'), NewValue::number('3')])],
            ]),
        ])->compact());
    }

    public function testStringsAreAnArrayOfEachInItsOrder(): void
    {
        self::assertSame('["b","a\\""]', NewValue::strings(['b', 'a"'])->compact());
        self::assertSame('[]', NewValue::strings([])->compact());
    }

    public function testAnArrayNestedDeeperThanTheStackGoesIsWritten(): void
    {
        $value = NewValue::null();
        for ($depth = 0; $depth < 10_000; $depth++) {
            $value = $depth % 2 === 0 ? NewValue::array([$value]) : NewValue::object([['a', $value]]);
        }
        $written = $value->compact();
        self::assertSame(str_repeat('{"a":[', 5_000) . 'null' . str_repeat(']}', 5_000), $written);
    }
}

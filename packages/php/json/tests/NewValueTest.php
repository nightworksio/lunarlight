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
    }
}

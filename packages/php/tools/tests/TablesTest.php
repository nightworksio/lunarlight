<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

use Lunarlight\Tools\Tables;
use PHPUnit\Framework\TestCase;
use RuntimeException;

final class TablesTest extends TestCase
{
    public function testTheTablesOfACrateAreReadByTheNamesOfItsConstants(): void
    {
        $tables = Tables::of('secret');
        self::assertSame('[REDACTED]', $tables['REDACTED'] ?? null);
        self::assertSame(['SID', 'PHPSESSID'], $tables['WHOLE_WORDS'] ?? null);
    }

    public function testACrateWithoutTablesIsAnError(): void
    {
        $this->expectException(RuntimeException::class);
        $this->expectExceptionMessage('crates/lunarlight-nothing/tables.json cannot be read');
        Tables::of('nothing');
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Tests;

use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Reason;
use Lunarlight\Statement\Internal\Limits;
use Lunarlight\Statement\Internal\Rows;
use Lunarlight\Statement\Unreadable;
use PHPUnit\Framework\TestCase;

final class RowsTest extends TestCase
{
    public function testAFileIsCutAsCsvCutsItWithinTheStatementsLimits(): void
    {
        $rows = Rows::all("a,b\n\nc,\"d\ne\"\nf", ',', new Limits());
        self::assertSame([1, 2, 3, 5], array_map(static fn($row): int => $row->line, $rows));
        self::assertSame(['c', "d\ne"], $rows[2]->cells());
        // A limit past what a reader counts is no limit a text reaches.
        self::assertCount(1, Rows::all('a,b', ',', new Limits(lines: PHP_INT_MAX, cells: PHP_INT_MAX)));
        // A text is not held to the file's bytes again.
        self::assertCount(1, Rows::all('ab,cd', ',', new Limits(bytes: 1)));
    }

    public function testEachRefusalOfCsvIsTheKindThisPackageNamesIt(): void
    {
        $limits = new Limits(line: 4, lines: 2, field: 2);
        foreach ([
            ['malformed', "a\nb,\"c\nd\n", new Limits()],
            ['too_many_lines', "a\nb\nc", $limits],
            ['line_too_long', "ab\nab,cde", new Limits(line: 4, field: 9)],
            ['field_too_long', "ab\nab,cde", new Limits(line: 9, field: 2)],
            ['too_many_cells', "a,b,c\nd,e,f,g", new Limits(cells: 3)],
            ['too_many_file_cells', "a,b\nc,d", new Limits(file_cells: 3)],
        ] as [$kind, $text, $set]) {
            try {
                Rows::all($text, ',', $set);
                self::fail("{$kind} was not refused");
            } catch (Unreadable $refused) {
                self::assertSame($kind, $refused->kind);
            }
        }
        // What a text already read cannot be refused for is named all the same.
        self::assertSame('too_large', Rows::refused(new CsvError(Reason::TooLarge, limit: 3))->kind);
        self::assertSame('not_text', Rows::refused(new CsvError(Reason::NotText, 1, 0))->kind);
    }
}

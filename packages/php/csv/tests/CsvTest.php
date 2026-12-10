<?php

declare(strict_types=1);

namespace Lunarlight\Csv\Tests;

use ArrayIterator;
use InvalidArgumentException;
use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Delimiter;
use Lunarlight\Csv\Encoding;
use Lunarlight\Csv\Guard;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Reason;
use Lunarlight\Csv\Row;
use Lunarlight\Csv\Writer;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;

final class CsvTest extends TestCase
{
    /**
     * Rows that a run fills to the bounds of a thousand bytes: carriage returns outside quotes, the
     * last of each the row's line end, and stray quotes, exactly; doubled quotes in quotes, the
     * quotes around them counted, each pair once.
     *
     * @return iterable<string, array{string, string}>
     */
    public static function runs(): iterable
    {
        yield 'carriage returns' => [str_repeat("\r", 1001) . "\n", str_repeat("\r", 1000)];
        yield 'stray quotes' => ['a' . str_repeat('"', 999) . "\n", 'a' . str_repeat('"', 999)];
        yield 'doubled quotes' => ['"' . str_repeat('""', 998) . "\"\n", str_repeat('"', 998)];
    }

    /**
     * A run of carriage returns or quotes is read as fast as text is, as a run and not a byte at a
     * time: the time it takes is held to that of text of as many bytes, the same machine timing
     * both, and not to a clock.
     */
    #[DataProvider('runs')]
    public function testARunIsReadAsFastAsText(string $row, string $cell): void
    {
        $limits = new Limits()->bytes(PHP_INT_MAX)->rows(PHP_INT_MAX)->rowBytes(1000)->cellBytes(1000);
        $read = new Reading($limits);
        $timed = static function (string $text) use ($read): float {
            $best = PHP_FLOAT_MAX;
            for ($try = 0; $try < 3; ++$try) {
                $start = hrtime(true);
                $read->text($text);
                $best = min($best, hrtime(true) - $start);
            }

            return $best;
        };
        $rows = 1000;
        self::assertSame([$cell], $read->text($row)->rows()[0]->cells());
        $text = $timed(str_repeat(str_repeat('a', 1000) . "\n", $rows));
        self::assertLessThan(20 * $text, $timed(str_repeat($row, $rows)));
    }

    public function testEachLimitIsSetByItsNameAndAnsweredByMost(): void
    {
        $limits = new Limits()->bytes(1)->rows(2)->rowBytes(3)->cellBytes(4);
        self::assertSame(
            [1, 2, 3, 4],
            [$limits->mostBytes(), $limits->mostRows(), $limits->mostRowBytes(), $limits->mostCellBytes()],
        );
        $default = new Limits();
        self::assertSame(
            [16 * 1024 * 1024, 100_000, 65_536, 16_384],
            [$default->mostBytes(), $default->mostRows(), $default->mostRowBytes(), $default->mostCellBytes()],
        );
    }

    public function testANegativeLimitIsRefused(): void
    {
        foreach ([
            static fn(): Limits => new Limits()->bytes(-1),
            static fn(): Limits => new Limits()->rows(-1),
            static fn(): Limits => new Limits()->rowBytes(-1),
            static fn(): Limits => new Limits()->cellBytes(-1),
        ] as $set) {
            try {
                $set();
                self::fail('a negative limit was taken');
            } catch (InvalidArgumentException $refused) {
                self::assertSame('a limit is a count, not -1', $refused->getMessage());
            }
        }
    }

    public function testADelimiterIsOneOfTheFourAReadingFinds(): void
    {
        $named = new Reading()->delimiter(Delimiter::Semicolon)->text('a;b');
        self::assertSame(Delimiter::Semicolon, $named->delimiter());
        $each = array_map(static fn(Delimiter $one): string => $one->value, Delimiter::cases());
        self::assertSame(Reading::DELIMITERS, $each);
        foreach (['', ';;', 'X', '"', "\n", "\r"] as $other) {
            self::assertNull(Delimiter::tryFrom($other));
        }
    }

    public function testATextThatIsNotUtf8IsRefusedWhereItStopsBeingIt(): void
    {
        $refused = self::refused(static fn() => new Reading()->text("a,b\nc\xFF"));
        $found = [$refused->reason(), $refused->line(), $refused->at(), $refused->most()];
        self::assertSame([Reason::NotText, 2, 5, null], $found);
        self::assertSame('not_text', $refused->kind());
    }

    public function testEachRefusalSaysWhatWhereAndHowMuchWithoutTheFile(): void
    {
        $limits = new Limits()->bytes(1);
        $reading = new Reading();
        foreach ([
            ['the file is larger than is read, which is 1 bytes', static fn() => $reading->limits($limits)->read('ab')],
            [
                'line 2: a byte is not text in an encoding that is read, at byte 2',
                static fn() => $reading->read("a\n\xFF"),
            ],
            ['line 3: a quoted cell has no closing quote', static fn() => $reading->text("a\nb\n\"c")],
            [
                'the file has more rows than are read, which is 1 rows',
                static fn() => $reading->limits(new Limits()->rows(1))->text("a\nb"),
            ],
            [
                'line 1: a row is longer than is read, which is 2 bytes',
                static fn() => $reading->limits(new Limits()->rowBytes(2))->text('abc'),
            ],
            [
                'line 1: a cell is longer than is read, which is 2 bytes',
                static fn() => $reading->limits(new Limits()->cellBytes(2))->text('abc'),
            ],
        ] as [$message, $read]) {
            self::assertSame($message, self::refused($read)->getMessage());
        }
        $large = self::refused(static fn() => new Reading()->limits($limits)->text('ab'));
        self::assertSame([null, null, 1], [$large->line(), $large->at(), $large->most()]);
    }

    public function testUtf16IsReadInEitherByteOrder(): void
    {
        // `a`, a tab, `b`, a line end, U+1F469 as a pair, a tab and `c`.
        $low = "\xFF\xFEa\x00\t\x00b\x00\r\x00\n\x00\x3D\xD8\x69\xDC\t\x00c\x00";
        $high = "\xFE\xFF\x00a\x00\t\x00b\x00\r\x00\n\xD8\x3D\xDC\x69\x00\t\x00c";
        foreach ([[$low, Encoding::Utf16Le], [$high, Encoding::Utf16Be]] as [$bytes, $encoding]) {
            $table = new Reading()->read($bytes);
            $read = [$table->encoding(), $table->marked(), $table->delimiter()->value];
            self::assertSame([$encoding, true, "\t"], $read);
            self::assertSame(["\u{1F469}", 'c'], $table->rows()[1]->cells());
        }
        // The last character of two bytes of UTF-8, the first of three, and the last of three.
        $widths = new Reading()->read("\xFE\xFF\x07\xFF\x08\x00\xFF\xFF");
        self::assertSame("\u{7FF}\u{800}\u{FFFF}", $widths->rows()[0]->cells()[0]);
        self::assertSame([], new Reading()->read("\xFF\xFE")->rows());
    }

    public function testTheTextOfBytesIsWhatAReadingReadsThemAs(): void
    {
        self::assertSame("a\nb", new Reading()->decode("\xFE\xFF\x00a\x00\n\x00b"));
        self::assertSame('ab', new Reading()->decode("\xEF\xBB\xBFab"));
        self::assertSame('é', new Reading()->windows1252()->decode("\xE9"));
        $refused = self::refused(static fn() => new Reading()->decode("a\n\xE9"));
        self::assertSame([Reason::NotText, 2, 2], [$refused->reason(), $refused->line(), $refused->at()]);
        $large = self::refused(static fn() => new Reading()->limits(new Limits()->bytes(1))->decode('ab'));
        self::assertSame(Reason::TooLarge, $large->reason());
    }

    public function testHalfOfAPairOrOfAUnitIsRefused(): void
    {
        foreach ([
            ["\xFF\xFE\x00\xDC", 1, 2],
            ["\xFF\xFE\x00\xD8a\x00", 1, 2],
            ["\xFF\xFEa\x00\n\x00\n\x00\x00\xD8", 3, 8],
            ["\xFF\xFE\x3D\xD8\x69\xDC\x69\xDC", 1, 6],
            ["\xFF\xFE\x00\xD8", 1, 2],
            ["\xFF\xFEa\x00b", 1, 4],
            ["\xFE\xFF\x00a\x00", 1, 4],
        ] as [$bytes, $line, $at]) {
            $refused = self::refused(static fn() => new Reading()->read($bytes));
            $found = [$refused->reason(), $refused->line(), $refused->at()];
            self::assertSame([Reason::NotText, $line, $at], $found, bin2hex($bytes));
        }
    }

    public function testWindows1252HasACharacterForEveryByte(): void
    {
        $high = implode('', array_map(chr(...), range(0x80, 0xFF)));
        $table = new Reading()->windows1252()->read($high);
        self::assertSame(Encoding::Windows1252, $table->encoding());
        $read = $table->rows()[0]->cells()[0];
        self::assertSame(
            "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8D}Ž\u{8F}\u{90}‘’“”•–—˜™š›œ\u{9D}žŸ\u{A0}",
            implode('', \array_slice(self::characters($read), 0, 33)),
        );
        self::assertStringEndsWith('þÿ', $read);
        self::assertSame("a\x7F", new Reading()->windows1252()->read("a\x7F")->rows()[0]->cells()[0]);
    }

    public function testAQuotedCarriageReturnBeforeTheLineEndIsACharacterOfItsCell(): void
    {
        $cells = static fn(string $text): array => array_map(
            static fn(Row $row): array => $row->cells(),
            new Reading()->delimiter(Delimiter::Comma)->text($text)->rows(),
        );
        self::assertSame([["a\r"], ['b']], $cells("\"a\r\"\nb"));
        self::assertSame([["a\r"], ['b']], $cells("\"a\r\"\r\nb"));
        self::assertSame([['a'], ['b']], $cells("a\r\nb"));
        self::assertSame([["a\r"]], $cells("a\r"));
        self::assertSame([["a\r", 'b']], $cells("a\r,b"));
    }

    public function testALineEndCountsTowardNoBoundWhetherItIsCrlfOrLf(): void
    {
        foreach ([new Limits()->rowBytes(2), new Limits()->cellBytes(2)] as $limits) {
            $reading = new Reading($limits, Delimiter::Comma);
            self::assertCount(1, $reading->text("ab\n")->rows());
            self::assertCount(1, $reading->text("ab\r\n")->rows());
            self::assertCount(2, $reading->text("ab\r\ncd")->rows());
            foreach (["ab\r", "ab\rc", "\"ab\r\"\n"] as $text) {
                self::refused(static fn() => $reading->text($text));
            }
        }
    }

    public function testARowOfMoreCellsThanAreReadIsRefusedOnItsLine(): void
    {
        $three = new Reading(new Limits()->cells(3), Delimiter::Comma);
        self::assertCount(2, $three->text("a,b,c\nd,e,f")->rows());
        foreach ([["a\nb,c,d,e", 2], [',,,', 1]] as [$text, $line]) {
            $refused = self::refused(static fn() => $three->text($text));
            $found = [$refused->reason(), $refused->line(), $refused->most()];
            self::assertSame([Reason::TooManyCells, $line, 3], $found);
        }
        $both = new Reading(new Limits()->cells(3)->rowBytes(3), Delimiter::Comma);
        self::assertSame(Reason::RowTooLong, self::refused(static fn() => $both->text('a,b,c'))->reason());
        $said = new CsvError(Reason::TooManyCells, 4, limit: 3)->getMessage();
        self::assertSame('line 4: a row has more cells than are read, which is 3 cells', $said);
        self::assertSame(16_384, new Limits()->mostCells());
    }

    public function testAFileOfMoreCellsThanAreReadIsRefusedWhole(): void
    {
        $five = new Reading(new Limits()->fileCells(5), Delimiter::Comma);
        self::assertCount(3, $five->text("a,b\nc,d\ne")->rows());
        foreach (["a,b\nc,d\ne,f", "a,b\nc,d\n\n,"] as $text) {
            $refused = self::refused(static fn() => $five->text($text));
            $found = [$refused->reason(), $refused->line(), $refused->most()];
            self::assertSame([Reason::TooManyFileCells, null, 5], $found);
        }
        $both = new Reading(new Limits()->cells(2)->fileCells(2), Delimiter::Comma);
        self::assertSame(Reason::TooManyCells, self::refused(static fn() => $both->text('a,b,c'))->reason());
        self::assertSame(1_048_576, new Limits()->mostFileCells());
        $said = new CsvError(Reason::TooManyFileCells, limit: 7)->getMessage();
        self::assertSame('the file has more cells than are read, which is 7 cells', $said);
    }

    public function testTheBoundsAreHeldWhereACharacterStarts(): void
    {
        // Each bound is passed at the end of a character, and the row's first where both are.
        $limits = new Limits(100, 100, 10, 7);
        $row = self::refused(static fn() => new Reading($limits)->text('a,1234567é'));
        self::assertSame(Reason::RowTooLong, $row->reason());
        $cell = new Limits(100, 100, 20, 7);
        $cellFirst = self::refused(static fn() => new Reading($cell)->text('a,1234567é'));
        self::assertSame(Reason::CellTooLong, $cellFirst->reason());
        // A carriage return that turns out to be a character leaves the row past its bound at once.
        $row = new Limits(100, 100, 3, 100);
        self::assertSame(Reason::RowTooLong, self::refused(static fn() => new Reading($row)->text("abc\rd"))->reason());
        // In quotes, a run of several bytes is held at its characters too.
        $quoted = new Limits(100, 100, 100, 3);
        $refused = self::refused(static fn() => new Reading($quoted)->text('"éé"'));
        self::assertSame(Reason::CellTooLong, $refused->reason());
        self::assertCount(1, new Reading(new Limits(100, 100, 100, 4))->text('"éé"')->rows());
    }

    public function testARowAnswersItsCellsAndWhetherItHoldsAnything(): void
    {
        $rows = new Reading()->text(" ,\u{3000}\nx,y")->rows();
        self::assertTrue($rows[0]->isBlank());
        self::assertFalse($rows[1]->isBlank());
        self::assertSame(['x', 'y', ''], [$rows[1]->cell(0), $rows[1]->cell(1), $rows[1]->cell(2)]);
        self::assertSame(['line' => 2, 'cells' => 2], $rows[1]->__debugInfo());
    }

    public function testNothingShowsACell(): void
    {
        $table = new Reading()->text("\u{FEFF}secret;word\n");
        self::assertSame(
            ['rows' => 1, 'delimiter' => ';', 'encoding' => 'utf-8', 'marked' => true],
            $table->__debugInfo(),
        );
        self::assertStringNotContainsString('secret', print_r($table, true));
        self::assertStringNotContainsString('secret', Dumps::of($table) . Dumps::of($table->rows()[0]));
        self::assertSame(['secret', 'word'], $table->rows()[0]->cells());
    }

    public function testTheDelimiterFoundIsTheOneThatCutsTheFirstRowIntoTheMostCells(): void
    {
        foreach ([
            ["a;b;c\n1,5;2;3", ';'],
            ["a\tb\tc,d", "\t"],
            ['a|b|c;d', '|'],
            ['a;b,c', ','],
            ['a|b;c', ';'],
            ["name\na;b", ','],
            ['', ','],
            ['"a;b;c",d', ','],
            ['"a;b', ','],
        ] as [$text, $delimiter]) {
            try {
                self::assertSame($delimiter, new Reading()->text($text)->delimiter()->value, $text);
            } catch (CsvError $refused) {
                self::assertSame('unclosed', $refused->kind());
            }
        }
        $short = new Reading()->limits(new Limits()->rowBytes(4));
        self::assertSame(';', $short->text("a;b\n")->delimiter()->value);
    }

    public function testAPlainDecimalNumberIsWrittenAsItIs(): void
    {
        foreach (['-5', '+5.5', '-0', '+00.10'] as $cell) {
            self::assertSame([$cell, $cell], [Guard::guarded($cell), Guard::unguarded($cell)]);
        }
        foreach (['-5e3', '- 5', '-5+1', '-.5', '-5.', '-5.5.5', ' -5', "-5\n", '+-5'] as $cell) {
            self::assertSame("'{$cell}", Guard::guarded($cell), (string) json_encode($cell));
        }
        self::assertSame(["'-5", "'-5"], [Guard::guarded("'-5"), Guard::unguarded("'-5")]);
    }

    public function testAWriterGuardsAndQuotesEachCell(): void
    {
        $writer = new Writer();
        self::assertSame('Café', $writer->cell('Café'));
        self::assertSame('', $writer->cell(''));
        self::assertSame("\"'\t=1\"", $writer->cell("\t=1"));
        self::assertSame("a;\"b;c\"\r\n", $writer->delimiter(Delimiter::Semicolon)->row(['a', 'b;c']));
        self::assertSame("\r\n", $writer->row([]));
        self::assertSame("a,b\r\n", $writer->row(new ArrayIterator(['a', 'b'])));
    }

    public function testACellThatStartsWithAMarkIsQuotedSoNoReaderTakesItForTheFiles(): void
    {
        $writer = new Writer();
        self::assertSame("\"\u{FEFF}a\"", $writer->cell("\u{FEFF}a"));
        self::assertSame("a\u{FEFF}", $writer->cell("a\u{FEFF}"));
        // The bytes a fuzzer found: UTF-16 whose first character after its mark is a second mark.
        $table = new Reading()->delimiter(Delimiter::Tab)->read("\xFE\xFF\xFE\xFF\xD1\xD5\xEF\xBB\xBF\xBB");
        $first = $table->rows()[0]->cells();
        self::assertSame(["\u{FEFF}\u{D1D5}\u{EFBB}\u{BFBB}"], $first);
        $again = new Reading()->delimiter(Delimiter::Comma)->text($writer->row($first));
        self::assertFalse($again->marked());
        self::assertSame($first, $again->rows()[0]->cells());
    }

    public function testEveryCellReadsBackAsItWasWritten(): void
    {
        $pieces = ['', "'", '=', ' ', "\t", "\r", "\n", 'a', '-', '＠', '5', '.'];
        foreach ($pieces as $first) {
            foreach ($pieces as $second) {
                foreach ($pieces as $third) {
                    $cell = $first . $second . $third;
                    self::assertSame($cell, Guard::unguarded(Guard::guarded($cell)), (string) json_encode($cell));
                }
            }
        }
        $cells = ['=1', "a,b;c\t|d", '"', "\r\n", "'tis", '-5', ' @x', ''];
        foreach (Delimiter::cases() as $delimiter) {
            $writer = new Writer($delimiter);
            $header = $writer->row(['h1', 'h2', 'h3', 'h4', 'h5', 'h6', 'h7', 'h8']);
            $file = Writer::MARK . $header . $writer->row($cells);
            $table = new Reading()->text($file);
            self::assertSame($delimiter->value, $table->delimiter()->value);
            self::assertSame($cells, array_map(Guard::unguarded(...), $table->rows()[1]->cells()));
        }
    }

    /** @return list<string> the characters of `text`, which is UTF-8 */
    private static function characters(string $text): array
    {
        $characters = preg_split('//u', $text, -1, PREG_SPLIT_NO_EMPTY);
        self::assertIsArray($characters);

        return $characters;
    }

    /** @param callable(): mixed $read */
    private static function refused(callable $read): CsvError
    {
        try {
            $read();
        } catch (CsvError $refused) {
            return $refused;
        }
        self::fail('nothing was refused');
    }
}

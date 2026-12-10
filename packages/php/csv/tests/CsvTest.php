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
use Lunarlight\Csv\Writer;
use Lunarlight\Tools\Dumps;
use PHPUnit\Framework\TestCase;

final class CsvTest extends TestCase
{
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

    public function testADelimiterIsOneCharacterOfAscii(): void
    {
        self::assertSame(';', new Reading()->delimiter(';')->text('a;b')->delimiter());
        self::assertSame("\x7F", new Reading()->delimiter("\x7F")->text('a')->delimiter());
        foreach (['', ';;', 'é', "\x80"] as $delimiter) {
            try {
                new Reading()->delimiter($delimiter);
                self::fail("{$delimiter} was taken");
            } catch (InvalidArgumentException $refused) {
                self::assertSame('a delimiter is one character of ASCII', $refused->getMessage());
            }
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
            self::assertSame([$encoding, true, "\t"], [$table->encoding(), $table->marked(), $table->delimiter()]);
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
                self::assertSame($delimiter, new Reading()->text($text)->delimiter(), $text);
            } catch (CsvError $refused) {
                self::assertSame('unclosed', $refused->kind());
            }
        }
        $short = new Reading()->limits(new Limits()->rowBytes(4));
        self::assertSame(';', $short->text("a;b\n")->delimiter());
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
        $table = new Reading()->delimiter("\t")->read("\xFE\xFF\xFE\xFF\xD1\xD5\xEF\xBB\xBF\xBB");
        $first = $table->rows()[0]->cells();
        self::assertSame(["\u{FEFF}\u{D1D5}\u{EFBB}\u{BFBB}"], $first);
        $again = new Reading()->delimiter(',')->text($writer->row($first));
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
            self::assertSame($delimiter->value, $table->delimiter());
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

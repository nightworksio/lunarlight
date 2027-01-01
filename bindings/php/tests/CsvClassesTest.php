<?php

declare(strict_types=1);

namespace Lunarlight\Native\Tests;

use Closure;
use Error;
use Exception;
use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Delimiter;
use Lunarlight\Csv\Guard;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Reason;
use Lunarlight\Csv\Row;
use Lunarlight\Csv\Table;
use Lunarlight\Csv\Writer;
use Lunarlight\Problem\Code;
use Lunarlight\Problem\Explain;
use Lunarlight\Problem\Problem;
use Lunarlight\Tests\Support\Said;
use Lunarlight\Tests\Support\Tables;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use TypeError;
use ValueError;

/**
 * The classes of `Lunarlight\Csv\`, for what the vectors do not ask: the crate's tables, a row's
 * cells by index, the text a file is read as, a cell written alone, what a refusal holds and
 * explains, what is refused before the crate is asked, and that only the extension makes a table, a
 * row or a refusal.
 */
final class CsvClassesTest extends TestCase
{
    public function testTheTablesAreTheCrates(): void
    {
        $tables = Tables::of('csv');
        $limits = new Limits();

        self::assertSame(
            [
                'DELIMITERS' => $tables['DELIMITERS'],
                'KINDS' => array_column(self::pairs($tables['KINDS']), 0),
                'MARK' => $tables['MARK'],
                'MOST_BYTES' => $tables['MOST_BYTES'],
                'MOST_CELLS' => $tables['MOST_CELLS'],
                'MOST_CELL_BYTES' => $tables['MOST_CELL_BYTES'],
                'MOST_FILE_CELLS' => $tables['MOST_FILE_CELLS'],
                'MOST_ROWS' => $tables['MOST_ROWS'],
                'MOST_ROW_BYTES' => $tables['MOST_ROW_BYTES'],
            ],
            [
                'DELIMITERS' => array_map(
                    static fn(Delimiter $delimiter): string => $delimiter->value,
                    Delimiter::cases(),
                ),
                'KINDS' => array_map(static fn(Reason $reason): string => $reason->value, Reason::cases()),
                'MARK' => Writer::MARK,
                'MOST_BYTES' => $limits->mostBytes(),
                'MOST_CELLS' => $limits->mostCells(),
                'MOST_CELL_BYTES' => $limits->mostCellBytes(),
                'MOST_FILE_CELLS' => $limits->mostFileCells(),
                'MOST_ROWS' => $limits->mostRows(),
                'MOST_ROW_BYTES' => $limits->mostRowBytes(),
            ],
        );
        foreach (self::pairs([$tables['SIGNS']])[0] as $sign) {
            self::assertSame("'{$sign}a", Guard::guarded("{$sign}a"), "{$sign} is guarded");
        }
    }

    public function testEachRefusalSaysWhatTheCrateSays(): void
    {
        $said = [
            'too_large' => self::refused(static fn(): Table => self::within(new Limits()->bytes(1), 'ab')),
            'not_text' => self::refused(static fn(): Table => new Reading()->read("a\xFF")),
            'unclosed' => self::refused(static fn(): Table => new Reading()->text('"a')),
            'too_many_rows' => self::refused(static fn(): Table => self::within(new Limits()->rows(1), "a\nb")),
            'row_too_long' => self::refused(static fn(): Table => self::within(new Limits()->rowBytes(1), 'ab')),
            'too_many_cells' => self::refused(static fn(): Table => self::within(new Limits()->cells(1), 'a,b')),
            'too_many_file_cells' => self::refused(
                static fn(): Table => self::within(new Limits()->fileCells(1), 'a,b'),
            ),
            'cell_too_long' => self::refused(static fn(): Table => self::within(new Limits()->cellBytes(1), 'ab')),
        ];

        foreach (self::pairs(Tables::of('csv')['KINDS']) as [$kind, $message]) {
            self::assertSame($kind, $said[$kind]->kind());
            self::assertSame(Reason::from($kind), $said[$kind]->reason());
            self::assertStringContainsString($message, $said[$kind]->getMessage());
            // A file too large is refused in the words every reader shares.
            $id = $kind === 'too_large' ? 'said.refused.file_too_large' : 'csv.kind.' . $kind;
            self::assertContains($id, Said::ids($said[$kind]->said()));
        }
        $large = $said['too_large'];
        self::assertSame([1, 1, 1], [$large->fileLine, $large->most, $large->at]);
        self::assertSame([2, 2], [$said['too_many_rows']->fileLine, $said['too_many_rows']->at]);
        self::assertSame([1, 0], [$said['unclosed']->fileLine, $said['unclosed']->at]);
        foreach (['too_many_rows', 'row_too_long', 'too_many_cells', 'too_many_file_cells', 'cell_too_long'] as $kind) {
            self::assertSame(1, $said[$kind]->most, "{$kind} says the limit it passed");
        }
        self::assertSame([1, 1, null], [$said['not_text']->fileLine, $said['not_text']->at, $said['not_text']->most]);
        self::assertSame(Reason::Unclosed, $said['unclosed']->reason);
    }

    /** @return array<string, array{Closure(): mixed, string, string}> */
    public static function explained(): array
    {
        $unread = 'Nothing in the file was read.';
        $larger = 'The file is larger in one place than this application reads.';
        $split = 'Check that it is the file you meant, and split it if it is.';

        return [
            'too_large' => [static fn(): Table => self::within(new Limits()->bytes(1), 'ab'), $larger, $split],
            'not_text' => [
                static fn(): Table => new Reading()->read("a\xFF"),
                $unread,
                'Save the file as UTF-8, and send it again.',
            ],
            'unclosed' => [
                static fn(): Table => new Reading()->text('"a'),
                $unread,
                'Check the file at that line, or ask for a copy that is whole.',
            ],
            'too_many_rows' => [static fn(): Table => self::within(new Limits()->rows(1), "a\nb"), $larger, $split],
            'row_too_long' => [static fn(): Table => self::within(new Limits()->rowBytes(1), 'ab'), $larger, $split],
            'too_many_cells' => [static fn(): Table => self::within(new Limits()->cells(1), 'a,b'), $larger, $split],
            'too_many_file_cells' => [
                static fn(): Table => self::within(new Limits()->fileCells(1), 'a,b'),
                $larger,
                $split,
            ],
            'cell_too_long' => [
                static fn(): Table => self::within(new Limits()->cellBytes(1), 'ab'),
                $larger,
                $split,
            ],
        ];
    }

    /** @param Closure(): mixed $call */
    #[DataProvider('explained')]
    public function testEachRefusalExplainsItselfAsTheCrateDoes(Closure $call, string $means, string $todo): void
    {
        $refused = self::refused($call);
        $code = Code::declare('ACME_E0011', 422, 'No file', 'Send another.', 'https://acme.example/errors');
        $explained = self::explain($refused, $code);

        self::assertSame(
            ['ACME_E0011', 'The CSV file cannot be read.', $means, $todo, $refused->getMessage()],
            [$explained->code->code, $explained->what, $explained->means, $explained->todo, $explained->detail()],
        );
    }

    public function testARowHandsItsCellsByIndex(): void
    {
        $table = new Reading()->text("name;city\nAda;\n ; \n");
        [$head, $short, $blank] = $table->rows();

        self::assertSame([Delimiter::Semicolon, 'utf-8', false], [$table->delimiter, $table->encoding, $table->marked]);
        self::assertSame([1, ['name', 'city']], [$head->line, $head->cells()]);
        self::assertSame(['Ada', '', ''], [$short->cell(0), $short->cell(1), $short->cell(5)]);
        self::assertSame([false, true], [$head->isBlank(), $blank->isBlank()]);
    }

    public function testAFileIsDecodedWithoutItsMarkOrRefused(): void
    {
        self::assertSame("a,b\n", new Reading()->decode("\u{FEFF}a,b\n"));
        self::assertSame("caf\u{E9}", new Reading()->windows1252()->decode("caf\xE9"));
        self::assertTrue(new Reading()->read("\u{FEFF}a\n")->marked);
        self::assertSame('not_text', self::refused(static fn(): string => new Reading()->decode("a\xFF"))->kind());
    }

    public function testAReadingCutsAtTheDelimiterItNames(): void
    {
        $table = new Reading()->delimiter(Delimiter::Pipe)->text("a,b|c\n");

        self::assertSame(['a,b', 'c'], $table->rows()[0]->cells());
    }

    public function testACellIsWrittenAloneAsInARow(): void
    {
        $writer = new Writer()->delimiter(Delimiter::Tab);

        self::assertSame("\"a\tb\"", $writer->cell("a\tb"));
        self::assertSame("'=1", $writer->cell('=1'));
        self::assertSame("a\t\"b\"\"\"\r\n", $writer->row(['a', 'b"']));
    }

    public function testACellThatIsNoStringIsATypeError(): void
    {
        $this->expectException(TypeError::class);
        $this->expectExceptionMessage('a cell is a string');
        // @phpstan-ignore argument.type (handed wrong on purpose, to be refused)
        new Writer()->row([1]);
    }

    /** @return array<string, array{Closure(): mixed, string}> */
    public static function belowZero(): array
    {
        $limit = 'a limit is a count from 0, not -1';

        return [
            'bytes' => [static fn(): Limits => new Limits()->bytes(-1), $limit],
            'rows' => [static fn(): Limits => new Limits()->rows(-1), $limit],
            'row bytes' => [static fn(): Limits => new Limits()->rowBytes(-1), $limit],
            'cells' => [static fn(): Limits => new Limits()->cells(-1), $limit],
            'file cells' => [static fn(): Limits => new Limits()->fileCells(-1), $limit],
            'cell bytes' => [static fn(): Limits => new Limits()->cellBytes(-1), $limit],
            'an index' => [
                static fn(): string => new Reading()->text('a')->rows()[0]->cell(-1),
                'an index of a cell is a count from 0, not -1',
            ],
        ];
    }

    /** @param Closure(): mixed $counted */
    #[DataProvider('belowZero')]
    public function testACountBelowZeroIsAValueError(Closure $counted, string $message): void
    {
        $this->expectException(ValueError::class);
        $this->expectExceptionMessage($message);
        $counted();
    }

    public function testWhatOnlyTheExtensionMakesIsNotMadeElsewhere(): void
    {
        $scope = self::class;
        self::assertSame(
            "Call to private Lunarlight\\Csv\\CsvError::__construct() from scope {$scope}",
            self::made(CsvError::class),
        );
        foreach ([Table::class, Row::class, Guard::class] as $class) {
            self::assertSame('You cannot instantiate this class from PHP.', self::made($class));
        }
    }

    /**
     * `table`, a list of lists of texts as the crate's tables write them.
     *
     * @return list<list<string>>
     */
    private static function pairs(mixed $table): array
    {
        self::assertIsList($table);

        return array_map(static function (mixed $row): array {
            self::assertIsList($row);

            return array_map(static fn(mixed $text): string => \is_string($text) ? $text : self::fail('no text'), $row);
        }, $table);
    }

    /** The table `text` is read into within `limits`. */
    private static function within(Limits $limits, string $text): Table
    {
        return new Reading()->limits($limits)->text($text);
    }

    /** What making an object of `class` from outside the extension throws, by its message. */
    private static function made(string $class): string
    {
        try {
            new $class();
        } catch (Error|Exception $refused) {
            return $refused->getMessage();
        }

        return 'made';
    }

    /** `error`, explained as the problem `code`, through the interface alone. */
    private static function explain(Explain $error, Code $code): Problem
    {
        return $error->explain($code);
    }

    /** The refusal `call` throws. */
    private static function refused(Closure $call): CsvError
    {
        try {
            $call();
        } catch (CsvError $refused) {
            return $refused;
        }
        self::fail('the call was not refused');
    }
}

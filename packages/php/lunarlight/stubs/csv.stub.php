<?php

// The classes ext-lunarlight registers for `csv`, as PHP declares them, for an analysis and for an
// editor, under `Lunarlight\Csv\`. A plain value is a `readonly` property, which the extension
// serves by a getter. It is never loaded: the extension defines these classes. The extension's
// `tests/StubTest.php` holds each class, property and method here to the extension's own.

declare(strict_types=1);

namespace Lunarlight\Csv {
    use Lunarlight\Problem\Code;
    use Lunarlight\Problem\Explain;
    use Lunarlight\Problem\Problem;
    use Lunarlight\Problem\Refusal;
    use RuntimeException;
    use SensitiveParameter;
    use TypeError;
    use ValueError;

    /** The character every cell of a row is cut at, its value. */
    enum Delimiter: string
    {
        /** `,`, what a file is written with unless it says otherwise. */
        case Comma = ',';

        /** `;`, what a spreadsheet writes where a comma is a decimal point. */
        case Semicolon = ';';

        /** A tab. */
        case Tab = "\t";

        /** `|`. */
        case Pipe = '|';
    }

    /** Why a file was not read, by the name each has in every language. */
    enum Reason: string
    {
        /** The file is larger than is read. */
        case TooLarge = 'too_large';

        /** A byte is not text in an encoding that is read. */
        case NotText = 'not_text';

        /** A quoted cell has no closing quote. */
        case Unclosed = 'unclosed';

        /** The file has more rows than are read. */
        case TooManyRows = 'too_many_rows';

        /** A row is longer than is read. */
        case RowTooLong = 'row_too_long';

        /** A row has more cells than are read. */
        case TooManyCells = 'too_many_cells';

        /** The file has more cells than are read. */
        case TooManyFileCells = 'too_many_file_cells';

        /** A cell is longer than is read. */
        case CellTooLong = 'cell_too_long';
    }

    /**
     * Why a file was not read: the reason, the byte of the file and its line, and the limit passed.
     * It holds nothing of the file. Only the extension makes one. Where the extension
     * carries `problem`, it explains itself as the problem its reader sees.
     */
    final class CsvError extends RuntimeException implements Explain, Refusal
    {
        /** What is wrong. */
        public readonly Reason $reason;

        /**
         * The line of the file `$at` is on, counted from 1 at `\n`: for a row, the line it starts on.
         * It is no `$line`, which an exception holds for the line of PHP it was made on.
         */
        public readonly int $fileLine;

        /**
         * The byte of the file it is at, from 0, its byte order mark counted: where the row refused
         * starts, the first row past the rows read, the byte that is not text, or the limit of a file
         * too large.
         */
        public readonly int $at;

        /** The limit passed, in bytes, rows or cells: for each reason but NotText and Unclosed. */
        public readonly ?int $most;

        private function __construct()
        {
        }

        /** What is wrong. */
        public function reason(): Reason
        {
        }

        /** What is wrong, in `snake_case`: the name of the reason, the same in every language. */
        public function kind(): string
        {
        }

        /**
         * This refusal, explained as the problem `code`: what happened, what it means and what to do,
         * with the refusal's message as its detail.
         */
        public function explain(Code $code): Problem
        {
        }

        /**
         * What it said in no language, by the id of its message in the crate's catalog and its
         * arguments by name, each private one `null`; or `null` where it said it in words alone.
         *
         * @return array{id: string, arguments: array<string, mixed>}|null
         */
        public function said(): ?array
        {
        }
    }

    /**
     * What a reading reads at most: the bytes of the file, its rows, the bytes of a row, the cells of
     * a row and of the file, and the bytes of a cell. Past one, the file is refused.
     */
    final class Limits
    {
        /** The reading's own limits, which a file a person exported fits. */
        public function __construct()
        {
        }

        /** @throws ValueError where it is below 0 */
        public function bytes(int $bytes): self
        {
        }

        /** @throws ValueError where it is below 0 */
        public function rows(int $rows): self
        {
        }

        /** @throws ValueError where it is below 0 */
        public function rowBytes(int $bytes): self
        {
        }

        /** @throws ValueError where it is below 0 */
        public function cells(int $cells): self
        {
        }

        /** @throws ValueError where it is below 0 */
        public function fileCells(int $cells): self
        {
        }

        /** @throws ValueError where it is below 0 */
        public function cellBytes(int $bytes): self
        {
        }

        /** The most bytes of a file. */
        public function mostBytes(): int
        {
        }

        /** The most rows. */
        public function mostRows(): int
        {
        }

        /** The most bytes of a row. */
        public function mostRowBytes(): int
        {
        }

        /** The most cells of a row. */
        public function mostCells(): int
        {
        }

        /** The most cells of the file. */
        public function mostFileCells(): int
        {
        }

        /** The most bytes of a cell. */
        public function mostCellBytes(): int
        {
        }
    }

    /**
     * How a file is read: within its limits, cut at the delimiter found or at the one it names, and
     * only UTF-8 and UTF-16 after its mark read, unless it reads bytes that are not UTF-8 as
     * Windows-1252.
     */
    final class Reading
    {
        /** Within the reading's own limits, the delimiter found, and only UTF-8 and UTF-16 read. */
        public function __construct()
        {
        }

        /** The same reading, within `limits`. */
        public function limits(Limits $limits): self
        {
        }

        /** The same reading, cutting every row at `delimiter` rather than at the one found. */
        public function delimiter(Delimiter $delimiter): self
        {
        }

        /** The same reading, with bytes that are not UTF-8 read as Windows-1252. */
        public function windows1252(): self
        {
        }

        /**
         * The rows of the file `bytes` hold.
         *
         * @throws CsvError that says why the file is not read
         */
        public function read(#[SensitiveParameter] string $bytes): Table
        {
        }

        /**
         * The text the file `bytes` hold is read as, before it is cut into rows, its byte order mark
         * left out.
         *
         * @throws CsvError that says why the file is not read as text
         */
        public function decode(#[SensitiveParameter] string $bytes): string
        {
        }

        /**
         * The rows of `text`, a file already read as text.
         *
         * @throws CsvError that says why the text is not read
         */
        public function text(#[SensitiveParameter] string $text): Table
        {
        }
    }

    /**
     * The rows of a file, with the delimiter they were cut at and the encoding they were read in. Its
     * cells are behind {@see Table::rows()}. Only the extension makes one.
     */
    final class Table
    {
        /** The delimiter its rows were cut at. */
        public readonly Delimiter $delimiter;

        /** The encoding it was read in, as WHATWG names it. */
        public readonly string $encoding;

        /** Whether a byte order mark was left out. */
        public readonly bool $marked;

        /**
         * Its rows, in the order of the file.
         *
         * @return list<Row>
         */
        public function rows(): array
        {
        }
    }

    /** One row of a file, with the line it starts on. Only the extension makes one. */
    final class Row
    {
        /** The line of the file it starts on, counted from 1. */
        public readonly int $line;

        /**
         * Its cells, in order.
         *
         * @return list<string>
         */
        public function cells(): array
        {
        }

        /**
         * The cell at `index`, from 0, or the empty text where the row is shorter.
         *
         * @throws ValueError where `index` is below 0
         */
        public function cell(int $index): string
        {
        }

        /** Whether no cell holds anything but whitespace. */
        public function isBlank(): bool
        {
        }
    }

    /**
     * Writes rows one at a time: a cell quoted where it holds the delimiter, a quote or a line end,
     * each with a guard where a spreadsheet would run it as a formula, and each row ending with
     * `\r\n`.
     */
    final class Writer
    {
        /** The byte order mark a file starts with, so a spreadsheet reads it as UTF-8. */
        public const string MARK = "\u{FEFF}";

        /** A writer that cuts at `,`. */
        public function __construct()
        {
        }

        /** The same writer, cutting at `delimiter`. */
        public function delimiter(Delimiter $delimiter): self
        {
        }

        /** `text` as one cell is written. */
        public function cell(#[SensitiveParameter] string $text): string
        {
        }

        /**
         * `cells` as one row is written, its line end and all.
         *
         * @param array<string> $cells
         * @throws TypeError where a cell is no string
         */
        public function row(#[SensitiveParameter] array $cells): string
        {
        }
    }

    /** The guard a written cell carries where a spreadsheet would run it as a formula. */
    final class Guard
    {
        /** `cell` as it is written: with a `'` before it where it starts with a formula's sign. */
        public static function guarded(#[SensitiveParameter] string $cell): string
        {
        }

        /** `cell` as a reader takes the guard off it where it finds one in a file. */
        public static function unguarded(#[SensitiveParameter] string $cell): string
        {
        }
    }
}

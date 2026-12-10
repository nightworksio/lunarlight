<?php

declare(strict_types=1);

namespace Lunarlight\Csv\Internal;

use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Limits;
use Lunarlight\Csv\Reason;
use Lunarlight\Csv\Row;
use SensitiveParameter;

/**
 * Cuts a text into rows of cells, as the Rust crate cuts it.
 *
 * A cell may be wrapped in double quotes, and then holds the delimiter, a line break or a doubled
 * quote as text. A quote opens a cell only at its very start: one further in is an inch mark or a
 * typing error, and is kept as written. A `\r` outside quotes that a `\n` follows is the row's line
 * end, so it is no character of the cell and counts toward no bound; until the `\n` comes it is
 * held aside, and a `\r` that no `\n` follows is a character of its cell after all.
 *
 * Every character that means anything here is ASCII, so the text is cut where one of them is, and
 * the bytes between are taken as one run. A run is whole characters, and the bounds are held where
 * a character starts, as the Rust reader holds them: of the row and the cell a run grows alike, the
 * one with less room left is passed first, and the row where both have as much.
 *
 * @internal
 */
final class Cutter
{
    /** The text read so far. */
    private int $at = 0;

    /** The line the row being read starts on, and the line the reader is on. */
    private int $start = 1;

    private int $line = 1;

    /** The bytes of the row so far. */
    private int $length = 0;

    /** @var list<Row> The rows read so far. */
    private array $found = [];

    /** The cells of the rows read before this one, which the file is held to with this one's. */
    private int $done = 0;

    /** @var list<string> The cells of the row so far. */
    private array $cells = [];

    private string $cell = '';

    /** Whether the reader is inside quotes, and whether this cell opened with one. */
    private bool $quoted = false;

    private bool $opened = false;

    /** Whether the cell ends in a `\r` outside quotes, which a `\n` would make the row's line end. */
    private bool $ending = false;

    private function __construct(
        #[SensitiveParameter]
        private readonly string $text,
        private readonly string $delimiter,
        private readonly Limits $limits,
    ) {}

    /**
     * The rows of `text`, its cells cut at `delimiter`, held to the limits, or the first alone where
     * `first` says so.
     *
     * @return list<Row>
     *
     * @throws CsvError where the text passes a limit, or a quote never closes
     */
    public static function rows(
        #[SensitiveParameter]
        string $text,
        string $delimiter,
        Limits $limits,
        bool $first = false,
    ): array {
        $cutter = new self($text, $delimiter, $limits);

        return $cutter->cut($first);
    }

    /**
     * @return list<Row>
     *
     * @throws CsvError
     */
    private function cut(bool $first): array
    {
        $size = \strlen($this->text);
        $stops = "\"\n\r" . $this->delimiter;
        while ($this->at < $size) {
            if ($this->quoted) {
                $this->quotedRun();
                continue;
            }
            $byte = $this->text[$this->at];
            if ($byte === "\n" || $byte === $this->delimiter) {
                if ($this->ended($byte === "\n") && $first) {
                    return $this->found;
                }
            } elseif ($byte === '"' && $this->cell === '' && !$this->opened) {
                [$this->quoted, $this->opened] = [true, true];
                $this->step(1);
            } elseif ($byte === "\r" || $byte === '"') {
                $this->cell .= $byte;
                $this->step(1);
                $this->ending = $byte === "\r";
                $this->held();
            } else {
                $this->run(max(1, strcspn($this->text, $stops, $this->at)));
            }
        }
        if ($this->quoted) {
            throw new CsvError(Reason::Unclosed, $this->start);
        }
        // A `\r` that ends the text is a character of its cell.
        $this->ending = false;
        $this->held();
        if ($this->cell !== '' || $this->cells !== [] || $this->opened) {
            $this->cells[] = $this->cell;
            $this->cell = '';
            $this->held();
            $this->found[] = new Row($this->start, $this->cells);
        }
        if (\count($this->found) > $this->limits->mostRows()) {
            throw new CsvError(Reason::TooManyRows, limit: $this->limits->mostRows());
        }

        return $this->found;
    }

    /**
     * Reads inside quotes: a run up to the next quote, a doubled quote as the one it says, or the
     * quote that closes the cell.
     *
     * @throws CsvError
     */
    private function quotedRun(): void
    {
        $run = strcspn($this->text, '"', $this->at);
        if ($run > 0) {
            $this->run($run);

            return;
        }
        if (($this->text[$this->at + 1] ?? '') === '"') {
            // The second quote is taken with the first, and counts toward no row, as the Rust
            // reader counts it.
            $this->cell .= '"';
            $this->length += 1;
            $this->at += 2;
            $this->held();

            return;
        }
        $this->quoted = false;
        $this->step(1);
    }

    /**
     * Ends the cell at a delimiter or a line feed, and the row at a line feed, and says whether a
     * row was ended.
     *
     * @throws CsvError
     */
    private function ended(bool $row): bool
    {
        $this->step(1);
        if ($row && $this->ending) {
            $this->cell = substr($this->cell, 0, -1);
        }
        $this->cells[] = $this->cell;
        [$this->cell, $this->opened, $this->ending] = ['', false, false];
        if ($row) {
            // The line end counts toward no row: the row it ends is held to its cells.
            $this->length = 0;
            $this->held();
            $this->done += \count($this->cells);
            $this->found[] = new Row($this->start, $this->cells);
            [$this->start, $this->cells] = [$this->line, []];
        }
        $this->held();

        return $row;
    }

    /**
     * Takes the next `bytes`, whole characters of a cell, into it, and holds the row and the cell
     * to their bounds as the Rust reader does a character at a time.
     *
     * @throws CsvError
     */
    private function run(int $bytes): void
    {
        $piece = substr($this->text, $this->at, $bytes);
        [$row, $cell] = [$this->length, \strlen($this->cell)];
        $this->cell .= $piece;
        $this->step($bytes, substr_count($piece, "\n"));
        $this->ending = false;
        // A run adds no row and no cell, so where it leaves both within their bounds, nothing is
        // passed.
        $within = $this->length <= $this->limits->mostRowBytes();
        if ($within && \strlen($this->cell) <= $this->limits->mostCellBytes()) {
            return;
        }
        // Where in the run each bound is passed, at the end of a character; the row is held first.
        $rowPassed = self::passed($piece, $this->limits->mostRowBytes() - $row);
        $cellPassed = self::passed($piece, $this->limits->mostCellBytes() - $cell);
        if ($rowPassed !== null && ($cellPassed === null || $rowPassed <= $cellPassed)) {
            throw new CsvError(Reason::RowTooLong, $this->start, limit: $this->limits->mostRowBytes());
        }

        throw new CsvError(Reason::CellTooLong, $this->start, limit: $this->limits->mostCellBytes());
    }

    /**
     * The end of the first character of `piece` past which more than `room` bytes of it are taken,
     * or nothing where the whole of it fits.
     */
    private static function passed(#[SensitiveParameter] string $piece, int $room): ?int
    {
        $size = \strlen($piece);
        if ($room >= $size) {
            return null;
        }
        $end = max($room, 0) + 1;
        while ($end < $size && (\ord($piece[$end]) & 0xC0) === 0x80) {
            ++$end;
        }

        return $end;
    }

    /** Moves past `bytes` of the text, `lines` line feeds among them, which the row counts. */
    private function step(int $bytes, ?int $lines = null): void
    {
        $lines ??= substr_count($this->text, "\n", $this->at, $bytes);
        $this->at += $bytes;
        $this->length += $bytes;
        $this->line += $lines;
    }

    /**
     * Throws where what is read so far passes a limit: the rows, the bytes of the row and of the
     * cell, the cells of the row and of the file, in that order. A `\r` held aside is not counted.
     *
     * @throws CsvError
     */
    private function held(): void
    {
        $aside = $this->ending ? 1 : 0;
        if (\count($this->found) > $this->limits->mostRows()) {
            throw new CsvError(Reason::TooManyRows, limit: $this->limits->mostRows());
        }
        if ($this->length - $aside > $this->limits->mostRowBytes()) {
            throw new CsvError(Reason::RowTooLong, $this->start, limit: $this->limits->mostRowBytes());
        }
        if (\strlen($this->cell) - $aside > $this->limits->mostCellBytes()) {
            throw new CsvError(Reason::CellTooLong, $this->start, limit: $this->limits->mostCellBytes());
        }
        if (\count($this->cells) > $this->limits->mostCells()) {
            throw new CsvError(Reason::TooManyCells, $this->start, limit: $this->limits->mostCells());
        }
        if ($this->done + \count($this->cells) > $this->limits->mostFileCells()) {
            throw new CsvError(Reason::TooManyFileCells, limit: $this->limits->mostFileCells());
        }
    }
}

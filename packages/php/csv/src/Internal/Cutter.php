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
        $stops = "\"\n\r{$this->delimiter}";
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
                // The quotes around a cell are no characters of it, but bytes of its row.
                [$this->quoted, $this->opened] = [true, true];
                $this->step(1);
                $this->held();
            } elseif ($byte === "\r" || $byte === '"') {
                $this->asides(strspn($this->text, "\r\"", $this->at));
            } else {
                // The byte is none of them, so the run holds it at least.
                $this->run(strcspn($this->text, $stops, $this->at));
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
     * Reads inside quotes: a run up to the next quote, or a run of quotes, each pair of which is a
     * doubled quote, the one it says, and an odd one last the quote that closes the cell.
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
        $quotes = strspn($this->text, '"', $this->at);
        // The second quote of a pair is taken with the first, and counts toward no row, as the Rust
        // reader counts it.
        $pairs = $quotes >> 1;
        if ($pairs > 0) {
            $this->take(str_repeat('"', $pairs), 2 * $pairs);
        }
        if ($quotes % 2 === 1) {
            $this->quoted = false;
            $this->step(1);
            $this->held();
        }
    }

    /**
     * Takes a run of `bytes` of `\r` and `"` outside quotes, none of which opens a cell, into it.
     *
     * Each is a character of the cell, but a `\r` is held aside until the next character comes,
     * and is then counted with it, so the bounds are held a byte at a time where the run passes
     * one. Where the whole run keeps within them, its last `\r` held aside, none of its bytes
     * passes one, and the run is taken at once: only its last byte can be the row's line end.
     *
     * @throws CsvError
     */
    private function asides(int $bytes): void
    {
        // How much is taken at once changes how long the run takes, and not what it reads as: a
        // byte at a time answers as the Rust reader does wherever a bound is passed, and the run at
        // once where none is.
        // @infection-ignore-all equivalent: the choice is seen in time alone
        $aside = $this->text[$this->at + $bytes - 1] === "\r" ? 1 : 0;
        $row = $this->length + $bytes - $aside <= $this->limits->mostRowBytes();
        $cell = \strlen($this->cell) + $bytes - $aside <= $this->limits->mostCellBytes();
        // @infection-ignore-all equivalent: the choice is seen in time alone
        $within = $row && $cell;
        $each = $within ? $bytes : 1;
        // A byte at a time, the run is left at the byte that passes a bound, which is thrown at.
        for ($left = $bytes; $left > 0; $left -= $each) {
            $part = substr($this->text, $this->at, $each);
            $this->cell .= $part;
            $this->step($each);
            $this->ending = $part[-1] === "\r";
            $this->held();
        }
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
        $this->take(substr($this->text, $this->at, $bytes), $bytes);
    }

    /**
     * Takes `piece`, whole characters, into the cell for the next `bytes` of the text, and holds the
     * row and the cell to their bounds as the Rust reader does a character at a time.
     *
     * @throws CsvError
     */
    private function take(#[SensitiveParameter] string $piece, int $bytes): void
    {
        [$row, $cell] = [$this->length, \strlen($this->cell)];
        $this->cell .= $piece;
        $this->at += $bytes;
        $this->length += \strlen($piece);
        $this->line += substr_count($piece, "\n");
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
        if ($rowPassed <= $cellPassed) {
            throw new CsvError(Reason::RowTooLong, $this->start, limit: $this->limits->mostRowBytes());
        }

        throw new CsvError(Reason::CellTooLong, $this->start, limit: $this->limits->mostCellBytes());
    }

    /**
     * The end of the first character of `piece` past which more than `room` bytes of it are taken,
     * which is past its end where the whole of it fits: a bound that the piece does not pass is
     * passed after one that it does.
     */
    private static function passed(#[SensitiveParameter] string $piece, int $room): int
    {
        $size = \strlen($piece);
        $end = min(max($room, 0), $size) + 1;
        while ($end < $size && (\ord($piece[$end]) & 0xC0) === 0x80) {
            ++$end;
        }

        return $end;
    }

    /** Moves past `bytes` of the text, which the row counts, and the line feeds among them. */
    private function step(int $bytes): void
    {
        $this->line += substr_count($this->text, "\n", $this->at, $bytes);
        $this->at += $bytes;
        $this->length += $bytes;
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

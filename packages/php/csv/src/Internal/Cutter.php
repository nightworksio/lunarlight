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
 * typing error, and is kept as written. Every character that means anything here is ASCII, so the
 * text is cut byte by byte: a character of several bytes is only ever part of a cell, and is
 * counted as its bytes.
 *
 * @internal
 */
final class Cutter
{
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
        $found = [];
        // The line the row being read starts on, and the cells it has so far.
        [$start, $cells] = [1, []];
        $cell = '';
        // Whether the reader is inside quotes, and whether this cell opened with one.
        [$quoted, $opened] = [false, false];
        [$line, $length] = [1, 0];
        $size = \strlen($text);
        for ($at = 0; $at < $size; ++$at) {
            $glyph = $text[$at];
            ++$length;
            if ($glyph === "\n") {
                ++$line;
            }
            if ($quoted) {
                if ($glyph === '"' && ($text[$at + 1] ?? '') === '"') {
                    $cell .= '"';
                    // The second quote is taken with the first, and counts toward no row, as the
                    // Rust reader counts it.
                    ++$at;
                } elseif ($glyph === '"') {
                    $quoted = false;
                } else {
                    $cell .= $glyph;
                }
            } elseif ($glyph === '"' && $cell === '' && !$opened) {
                [$quoted, $opened] = [true, true];
            } elseif ($glyph === $delimiter || $glyph === "\n") {
                if ($glyph === "\n" && str_ends_with($cell, "\r")) {
                    $cell = substr($cell, 0, -1);
                }
                $cells[] = $cell;
                [$cell, $opened] = ['', false];
                if ($glyph === "\n") {
                    $found[] = new Row($start, $cells);
                    if ($first) {
                        return $found;
                    }
                    [$start, $cells] = [$line, []];
                    $length = 0;
                }
            } else {
                $cell .= $glyph;
            }
            self::held($found, $length, $cell, $start, $limits);
        }
        if ($quoted) {
            throw new CsvError(Reason::Unclosed, $start);
        }
        if ($cell !== '' || $cells !== [] || $opened) {
            $cells[] = $cell;
            $found[] = new Row($start, $cells);
        }
        if (\count($found) > $limits->mostRows()) {
            throw new CsvError(Reason::TooManyRows, limit: $limits->mostRows());
        }

        return $found;
    }

    /**
     * Throws where what is read so far passes a limit, in the row that starts on line `start`.
     *
     * @param list<Row> $found
     *
     * @throws CsvError
     */
    private static function held(
        #[SensitiveParameter]
        array $found,
        int $length,
        #[SensitiveParameter]
        string $cell,
        int $start,
        Limits $limits,
    ): void {
        if (\count($found) > $limits->mostRows()) {
            throw new CsvError(Reason::TooManyRows, limit: $limits->mostRows());
        }
        if ($length > $limits->mostRowBytes()) {
            throw new CsvError(Reason::RowTooLong, $start, limit: $limits->mostRowBytes());
        }
        if (\strlen($cell) > $limits->mostCellBytes()) {
            throw new CsvError(Reason::CellTooLong, $start, limit: $limits->mostCellBytes());
        }
    }
}

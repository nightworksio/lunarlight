<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use SensitiveParameter;

/**
 * Writes rows of cells as CSV that a spreadsheet opens as text.
 *
 * Each cell is guarded where a spreadsheet would run it as a formula, and quoted where it holds a
 * quote, a line end or any delimiter a reader may cut at, or starts with a byte order mark, its
 * quotes doubled, so that it reads back whole whichever delimiter the reader finds. A row ends
 * with `\r\n`.
 */
final readonly class Writer
{
    /** The byte order mark, written first, that makes Excel read a file as UTF-8. */
    public const string MARK = "\u{FEFF}";

    /** What makes a cell quoted. */
    private const string QUOTED = "\"\r\n,;\t|";

    public function __construct(private Delimiter $delimiter = Delimiter::Comma) {}

    /** The same writer, cutting cells with `delimiter`. */
    public function delimiter(Delimiter $delimiter): self
    {
        return new self($delimiter);
    }

    /**
     * `text` as one cell: guarded, and quoted where it must be. A cell that starts with a byte order
     * mark is quoted too: as the first cell of a file it would be read as the file's own mark and
     * left out, and in quotes it is a character of its cell.
     */
    public function cell(#[SensitiveParameter] string $text): string
    {
        $safe = Guard::guarded($text);
        $quoted = str_starts_with($safe, self::MARK) || strpbrk($safe, self::QUOTED) !== false;

        return $quoted ? '"' . str_replace('"', '""', $safe) . '"' : $safe;
    }

    /**
     * `cells` as one row, each written as {@see Writer::cell()} writes it, ended with `\r\n`. A row
     * of no cells is an empty line, which a reader reads as a row of one empty cell.
     *
     * @param iterable<string> $cells
     */
    public function row(#[SensitiveParameter] iterable $cells): string
    {
        $written = [];
        foreach ($cells as $cell) {
            $written[] = $this->cell($cell);
        }

        return implode($this->delimiter->value, $written) . "\r\n";
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use SensitiveParameter;

/** The rows of a file, with the delimiter they were cut at and the encoding they were read in. */
final readonly class Table
{
    /**
     * @param list<Row> $rows
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        private array $rows,
        private string $delimiter,
        private Encoding $encoding,
        private bool $marked,
    ) {}

    /** @return list<Row> Its rows, in the order of the file. */
    public function rows(): array
    {
        return $this->rows;
    }

    /** The delimiter its rows were cut at: the one named, or the one found. */
    public function delimiter(): string
    {
        return $this->delimiter;
    }

    /** The encoding the file was read in. */
    public function encoding(): Encoding
    {
        return $this->encoding;
    }

    /** Whether the file opened with a byte order mark, which no cell holds. */
    public function marked(): bool
    {
        return $this->marked;
    }

    /**
     * How many rows there are and how they were read, and never what a cell holds.
     *
     * @return array{rows: int, delimiter: string, encoding: string, marked: bool}
     */
    public function __debugInfo(): array
    {
        return [
            'rows' => \count($this->rows),
            'delimiter' => $this->delimiter,
            'encoding' => $this->encoding->value,
            'marked' => $this->marked,
        ];
    }
}

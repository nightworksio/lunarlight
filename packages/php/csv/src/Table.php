<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * The rows of a file, with the delimiter they were cut at and the encoding they were read in.
 *
 * A dump shows its rows by their count alone: they are held in a `SensitiveParameterValue`, so
 * neither `var_export`, a cast to an array nor `json_encode` reads them, and a table is not
 * serialised.
 */
final readonly class Table
{
    /** Its rows, out of every dump's reach. */
    private SensitiveParameterValue $rows;

    /**
     * @param list<Row> $rows
     *
     * @internal
     */
    public function __construct(
        #[SensitiveParameter]
        array $rows,
        private Delimiter $delimiter,
        private Encoding $encoding,
        private bool $marked,
    ) {
        $this->rows = new SensitiveParameterValue($rows);
    }

    /** @return list<Row> Its rows, in the order of the file. */
    public function rows(): array
    {
        /** @var list<Row> */
        return $this->rows->getValue();
    }

    /** The delimiter its rows were cut at: the one named, or the one found. */
    public function delimiter(): Delimiter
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
            'rows' => \count($this->rows()),
            'delimiter' => $this->delimiter->value,
            'encoding' => $this->encoding->value,
            'marked' => $this->marked,
        ];
    }
}

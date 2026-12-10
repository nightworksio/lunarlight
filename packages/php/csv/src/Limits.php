<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

use InvalidArgumentException;
use Lunarlight\Bytes\Bounds;

/**
 * How much of a CSV file is read: its bytes, its rows, one row, the cells of one row and of the whole
 * file, and one cell.
 *
 * A cap on a file is a cap on the file, not on what it is read into: one row of two million
 * cells, or a hundred thousand rows of one, fits under a few megabytes and is many times that in
 * memory. So each thing that grows with the file has a limit of its own, and a file past one is
 * refused with the limit named, before the rest is read. By default they hold every export a
 * person downloads from a bank or a shop over several years, as in Rust.
 *
 * `new Limits()` gives those, and each method that sets a bound answers new limits.
 */
final readonly class Limits
{
    /** 16 MiB of file, counted before it is decoded. */
    public const int MOST_BYTES = 16 * 1024 * 1024;

    /** 100 000 rows. */
    public const int MOST_ROWS = 100_000;

    /** 64 KiB of one row, as it is held once read: the longest row decides how much is held at once. */
    public const int MOST_ROW_BYTES = 64 * 1024;

    /** 16 KiB of one cell. */
    public const int MOST_CELL_BYTES = 16 * 1024;

    /**
     * 16 384 cells of one row, the most columns a spreadsheet holds: an empty cell is a byte of the
     * file and a string in memory, so a row of delimiters alone is many times larger read than
     * written.
     */
    public const int MOST_CELLS = 16_384;

    /**
     * 1 048 576 cells of the whole file, a spreadsheet's rows: an empty cell is held as a string of
     * a few dozen bytes, so a file of delimiters alone is held in a few tens of megabytes at most.
     */
    public const int MOST_FILE_CELLS = 1_048_576;

    /** @throws InvalidArgumentException where a bound is negative */
    public function __construct(
        private int $bytes = self::MOST_BYTES,
        private int $rows = self::MOST_ROWS,
        private int $rowBytes = self::MOST_ROW_BYTES,
        private int $cellBytes = self::MOST_CELL_BYTES,
        private int $cells = self::MOST_CELLS,
        private int $fileCells = self::MOST_FILE_CELLS,
    ) {
        Bounds::counts($bytes, $rows, $rowBytes, $cellBytes, $cells, $fileCells);
    }

    /**
     * The same limits, reading at most `bytes` of a file, counted before they are decoded.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function bytes(int $bytes): self
    {
        return new self($bytes, $this->rows, $this->rowBytes, $this->cellBytes, $this->cells, $this->fileCells);
    }

    /**
     * The same limits, reading at most `rows` rows.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function rows(int $rows): self
    {
        return new self($this->bytes, $rows, $this->rowBytes, $this->cellBytes, $this->cells, $this->fileCells);
    }

    /**
     * The same limits, reading at most `bytes` of one row as it is read: each character counts its
     * bytes of UTF-8, a line end inside a quoted cell included, a doubled quote counts as the one
     * quote it says, and the line end that ends the row, `\n` or `\r\n`, counts nothing.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function rowBytes(int $bytes): self
    {
        return new self($this->bytes, $this->rows, $bytes, $this->cellBytes, $this->cells, $this->fileCells);
    }

    /**
     * The same limits, reading at most `bytes` of one cell, its quotes left out.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function cellBytes(int $bytes): self
    {
        return new self($this->bytes, $this->rows, $this->rowBytes, $bytes, $this->cells, $this->fileCells);
    }

    /**
     * The same limits, reading at most `cells` cells of one row.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function cells(int $cells): self
    {
        return new self($this->bytes, $this->rows, $this->rowBytes, $this->cellBytes, $cells, $this->fileCells);
    }

    /**
     * The same limits, reading at most `cells` cells of the whole file.
     *
     * @throws InvalidArgumentException where it is negative
     */
    public function fileCells(int $cells): self
    {
        return new self($this->bytes, $this->rows, $this->rowBytes, $this->cellBytes, $this->cells, $cells);
    }

    /** The most bytes of a file that are read. */
    public function mostBytes(): int
    {
        return $this->bytes;
    }

    /** The most rows that are read. */
    public function mostRows(): int
    {
        return $this->rows;
    }

    /** The most bytes of one row that are read. */
    public function mostRowBytes(): int
    {
        return $this->rowBytes;
    }

    /** The most cells of one row that are read. */
    public function mostCells(): int
    {
        return $this->cells;
    }

    /** The most cells of the whole file that are read. */
    public function mostFileCells(): int
    {
        return $this->fileCells;
    }

    /** The most bytes of one cell that are read. */
    public function mostCellBytes(): int
    {
        return $this->cellBytes;
    }
}

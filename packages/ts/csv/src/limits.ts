// How much of a file is read.

import { counts } from '@nightworksio/lunarlight-shared';

/** 16 MiB of file, counted before it is decoded. */
export const MOST_BYTES: number = 16 * 1024 * 1024;

/** 100 000 rows. */
export const MOST_ROWS = 100_000;

/** 64 KiB of one row, as it is held once read: the longest row decides how much is held at once. */
export const MOST_ROW_BYTES: number = 64 * 1024;

/**
 * 16 384 cells of one row, the most columns a spreadsheet holds: an empty cell is a byte of the file
 * and a string in memory, so a row of delimiters alone is many times larger read than written.
 */
export const MOST_CELLS = 16_384;

/**
 * 1 048 576 cells of the whole file, a spreadsheet's rows: an empty cell is held as a string of a few
 * dozen bytes, so a file of delimiters alone is held in a few tens of megabytes at most.
 */
export const MOST_FILE_CELLS = 1_048_576;

/** 16 KiB of one cell. */
export const MOST_CELL_BYTES: number = 16 * 1024;

/**
 * How much of a CSV file is read: its bytes, its rows, one row, the cells of one row and of the whole
 * file, and one cell.
 *
 * A cap on a file is a cap on the file, not on what it is read into: one row of two million cells,
 * or a hundred thousand rows of one, fits under a few megabytes and is many times that in memory.
 * So each thing that grows with the file has a limit of its own, and a file past one is refused
 * with the limit named, before the rest is read. Every count is of bytes of UTF-8, as in Rust.
 *
 * `new Limits()` gives the defaults, and each method that sets a bound answers new limits.
 */
export class Limits {
    readonly #bytes: number;
    readonly #rows: number;
    readonly #rowBytes: number;
    readonly #cellBytes: number;
    readonly #cells: number;
    readonly #fileCells: number;

    /** @throws {RangeError} where a bound is not a whole number, or is negative */
    constructor(
        bytes: number = MOST_BYTES,
        rows: number = MOST_ROWS,
        rowBytes: number = MOST_ROW_BYTES,
        cellBytes: number = MOST_CELL_BYTES,
        cells: number = MOST_CELLS,
        fileCells: number = MOST_FILE_CELLS,
    ) {
        [this.#bytes, this.#rows, this.#rowBytes, this.#cellBytes, this.#cells, this.#fileCells] =
            counts(bytes, rows, rowBytes, cellBytes, cells, fileCells);
    }

    /**
     * The same limits, reading at most `bytes` of a file, counted before they are decoded.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(
            bytes,
            this.#rows,
            this.#rowBytes,
            this.#cellBytes,
            this.#cells,
            this.#fileCells,
        );
    }

    /**
     * The same limits, reading at most `rows` rows.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    rows(rows: number): Limits {
        return new Limits(
            this.#bytes,
            rows,
            this.#rowBytes,
            this.#cellBytes,
            this.#cells,
            this.#fileCells,
        );
    }

    /**
     * The same limits, reading at most `bytes` of one row as it is read: each character counts its
     * bytes of UTF-8, a line end inside a quoted cell included, a doubled quote counts as the one
     * quote it says, and the line end that ends the row, `\n` or `\r\n`, counts nothing.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    rowBytes(bytes: number): Limits {
        return new Limits(
            this.#bytes,
            this.#rows,
            bytes,
            this.#cellBytes,
            this.#cells,
            this.#fileCells,
        );
    }

    /**
     * The same limits, reading at most `bytes` of one cell, its quotes left out.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    cellBytes(bytes: number): Limits {
        return new Limits(
            this.#bytes,
            this.#rows,
            this.#rowBytes,
            bytes,
            this.#cells,
            this.#fileCells,
        );
    }

    /**
     * The same limits, reading at most `cells` cells of one row.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    cells(cells: number): Limits {
        return new Limits(
            this.#bytes,
            this.#rows,
            this.#rowBytes,
            this.#cellBytes,
            cells,
            this.#fileCells,
        );
    }

    /**
     * The same limits, reading at most `cells` cells of the whole file.
     *
     * @throws {RangeError} where it is not a whole number, or is negative
     */
    fileCells(cells: number): Limits {
        return new Limits(
            this.#bytes,
            this.#rows,
            this.#rowBytes,
            this.#cellBytes,
            this.#cells,
            cells,
        );
    }

    /** The most bytes of a file that are read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most rows that are read. */
    mostRows(): number {
        return this.#rows;
    }

    /** The most bytes of one row that are read. */
    mostRowBytes(): number {
        return this.#rowBytes;
    }

    /** The most cells of one row that are read. */
    mostCells(): number {
        return this.#cells;
    }

    /** The most cells of the whole file that are read. */
    mostFileCells(): number {
        return this.#fileCells;
    }

    /** The most bytes of one cell that are read. */
    mostCellBytes(): number {
        return this.#cellBytes;
    }
}

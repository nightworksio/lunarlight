<?php

declare(strict_types=1);

namespace Lunarlight\Csv;

/** Why a file is not read, by the name it has in every language. */
enum Reason: string
{
    /** The file has more bytes than are read, counted before they are decoded. */
    case TooLarge = 'too_large';
    /**
     * A byte is not text in an encoding that is read: UTF-8, UTF-16 after its byte order mark, or
     * Windows-1252 where the caller reads it. Half of a UTF-16 surrogate pair is refused too,
     * never replaced.
     */
    case NotText = 'not_text';
    /** A quoted cell has no closing quote before the file ends. */
    case Unclosed = 'unclosed';
    /** The file has more rows than are read. */
    case TooManyRows = 'too_many_rows';
    /** A row is longer than is read. */
    case RowTooLong = 'row_too_long';
    /** A row has more cells than are read. */
    case TooManyCells = 'too_many_cells';
    /** The file has more cells than are read, all its rows together. */
    case TooManyFileCells = 'too_many_file_cells';
    /** A cell is longer than is read. */
    case CellTooLong = 'cell_too_long';

    /** What the reason says, without where or how much, as the Rust crate says it. */
    public function says(): string
    {
        return match ($this) {
            self::TooLarge => 'the file is larger than is read',
            self::NotText => 'a byte is not text in an encoding that is read',
            self::Unclosed => 'a quoted cell has no closing quote',
            self::TooManyRows => 'the file has more rows than are read',
            self::RowTooLong => 'a row is longer than is read',
            self::TooManyCells => 'a row has more cells than are read',
            self::TooManyFileCells => 'the file has more cells than are read',
            self::CellTooLong => 'a cell is longer than is read',
        };
    }
}

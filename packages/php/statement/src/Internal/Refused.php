<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Statement\Unreadable;

/**
 * The refusals of the package's own reader, worded as the Rust crate words them. Each says where
 * the reader stopped, by a line counted from one or by a limit, and nothing the file holds.
 *
 * @internal
 */
final class Refused
{
    public static function tooLarge(int $limit): Unreadable
    {
        return new Unreadable("the file is larger than {$limit} bytes", 'too_large');
    }

    public static function lineTooLong(int $line, int $limit): Unreadable
    {
        return new Unreadable("line {$line} is longer than {$limit} bytes", 'line_too_long');
    }

    public static function tooManyLines(int $limit): Unreadable
    {
        return new Unreadable("the file has more than {$limit} lines", 'too_many_lines');
    }

    public static function fieldTooLong(int $line, int $limit): Unreadable
    {
        return new Unreadable("the field ending on line {$line} is longer than {$limit} bytes", 'field_too_long');
    }

    public static function tooManyCells(int $line, int $limit): Unreadable
    {
        return new Unreadable("the row on line {$line} has more than {$limit} cells", 'too_many_cells');
    }

    public static function tooManyFileCells(int $limit): Unreadable
    {
        return new Unreadable("the file has more than {$limit} cells", 'too_many_file_cells');
    }

    public static function tooManyEntries(int $limit): Unreadable
    {
        return new Unreadable("the file holds more than {$limit} entries", 'too_many_entries');
    }

    public static function tooDeep(int $limit): Unreadable
    {
        return new Unreadable("the XML nests deeper than {$limit} elements", 'too_deep');
    }

    public static function notText(): Unreadable
    {
        return new Unreadable('the file is not text in the encoding its format uses', 'not_text');
    }

    public static function dtd(int $line): Unreadable
    {
        return new Unreadable("line {$line} declares a document type", 'dtd');
    }

    public static function entity(int $line): Unreadable
    {
        return new Unreadable("line {$line} refers to an entity XML does not define", 'entity');
    }

    public static function notThisFormat(): Unreadable
    {
        return new Unreadable('the file is not the format it was read as', 'not_this_format');
    }

    public static function malformed(int $line): Unreadable
    {
        return new Unreadable("line {$line} is not shaped as the format requires", 'malformed');
    }

    public static function badTotal(int $line): Unreadable
    {
        return new Unreadable("the totals on line {$line} are not those of the records before it", 'bad_total');
    }

    public static function badAmount(int $line): Unreadable
    {
        return new Unreadable("the amount on line {$line} is not a number", 'bad_amount');
    }

    public static function amountOutOfRange(int $line): Unreadable
    {
        return new Unreadable("the amount on line {$line} is too large", 'amount_out_of_range');
    }

    public static function badDate(int $line): Unreadable
    {
        return new Unreadable("the date on line {$line} is not a day", 'bad_date');
    }

    public static function badCurrency(int $line): Unreadable
    {
        return new Unreadable("the currency on line {$line} is not three letters", 'bad_currency');
    }

    public static function badDirection(int $line): Unreadable
    {
        return new Unreadable("line {$line} does not say whether the money came in or went out", 'bad_direction');
    }

    public static function noAccount(int $line): Unreadable
    {
        return new Unreadable("the entry on line {$line} comes before any account is named", 'no_account');
    }

    public static function noCurrency(int $line): Unreadable
    {
        return new Unreadable("the entry on line {$line} comes before any currency is stated", 'no_currency');
    }

    public static function noDate(int $line): Unreadable
    {
        return new Unreadable("the entry on line {$line} states no day", 'no_date');
    }

    public static function missingColumn(string $name): Unreadable
    {
        return new Unreadable("the header has no `{$name}` column", 'missing_column');
    }

    public static function duplicateColumn(): Unreadable
    {
        return new Unreadable('the header names a column twice', 'duplicate_column');
    }

    public static function raggedRow(int $line): Unreadable
    {
        return new Unreadable("the row on line {$line} is not as wide as the header", 'ragged_row');
    }

    public static function unknownEvent(int $line): Unreadable
    {
        return new Unreadable("the row on line {$line} is of an event the profile does not know", 'unknown_event');
    }

    public static function unsupportedLanguage(): Unreadable
    {
        return new Unreadable('the header matches no language the reader has a profile for', 'unsupported_language');
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Delimiter;
use Lunarlight\Csv\Limits as CsvLimits;
use Lunarlight\Csv\Reading;
use Lunarlight\Csv\Reason;
use Lunarlight\Csv\Row;
use Lunarlight\Statement\Unreadable;
use SensitiveParameter;

/**
 * A bank's delimited file cut into rows of cells, as the csv package cuts it, within the
 * statement's limits of a line, the lines and a field.
 *
 * @internal
 */
final class Rows
{
    /**
     * The rows of `text`, its cells cut at `delimiter`. The file was held to its bytes before it
     * was decoded, so the text is not held to them again: Windows-1252 decodes into more bytes
     * than it was.
     *
     * @return list<Row>
     *
     * @throws Unreadable the error of the limit the text passes, and `malformed` for a quoted cell
     *                    that never closes, each on the line its row starts
     */
    public static function all(#[SensitiveParameter] string $text, string $delimiter, Limits $limits): array
    {
        $held = new CsvLimits(
            PHP_INT_MAX,
            $limits->lines,
            $limits->line,
            $limits->field,
            $limits->cells,
            $limits->file_cells,
        );

        try {
            return new Reading($held, Delimiter::from($delimiter))->text($text)->rows();
        } catch (CsvError $refused) {
            throw self::refused($refused);
        }
    }

    /** `refused` as the kind this package names it: a line, the lines and a field are a row, the rows and a cell. */
    public static function refused(CsvError $refused): Unreadable
    {
        // A reason that names no line, or no bound, is one whose refusal takes neither.
        // @infection-ignore-all equivalent: a reason without a line takes none
        $line = $refused->line() ?? 0;
        // @infection-ignore-all equivalent: a reason without a bound takes none
        $most = $refused->most() ?? 0;

        return match ($refused->reason()) {
            Reason::Unclosed => Refused::malformed($line),
            Reason::RowTooLong => Refused::lineTooLong($line, $most),
            Reason::TooManyRows => Refused::tooManyLines($most),
            Reason::CellTooLong => Refused::fieldTooLong($line, $most),
            Reason::TooManyCells => Refused::tooManyCells($line, $most),
            Reason::TooManyFileCells => Refused::tooManyFileCells($most),
            Reason::TooLarge => Refused::tooLarge($most),
            Reason::NotText => Refused::notText(),
        };
    }
}

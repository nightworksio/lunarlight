<?php

declare(strict_types=1);

namespace Lunarlight\Statement;

use Lunarlight\Bytes\Extension;
use Lunarlight\Bytes\Text;
use Lunarlight\Native\Statement\Options as NativeOptions;
use Lunarlight\Statement\Internal\Limits;
use SensitiveParameter;
use ValueError;

/**
 * What a reader is told besides the file: the year it is read in, which settles a two-digit year,
 * and the limits the file is held to.
 */
final readonly class Options
{
    /** The earliest year a reader reads in. */
    public const int EARLIEST_YEAR = -32_768;

    /** The latest year a reader reads in. */
    public const int LATEST_YEAR = 32_767;

    /**
     * Every limit by its name: the most bytes a file has, the most bytes a line has, the most
     * lines a file has, the most bytes a field has, the most entries a file holds, and how deep
     * the elements of an XML document are nested.
     *
     * @var array{bytes: int, line: int, lines: int, field: int, entries: int, depth: int}
     */
    public array $limits;

    /**
     * The options of a file read in `year`, with the limits `limits` lowers or raises by name.
     * A limit it does not name keeps its default.
     *
     * @param array<array-key, mixed> $limits
     *
     * @throws ValueError for a year outside what a reader reads, a limit that is not a whole
     *                    number of zero or more, or one there is not
     */
    public function __construct(public int $year, #[SensitiveParameter] array $limits = [])
    {
        if (Extension::answers('statement')) {
            // The extension refuses what it cannot take in the words the checks below refuse
            // it in, and what it takes they take too.
            new NativeOptions($year, $limits);
        }
        if ($year < self::EARLIEST_YEAR || $year > self::LATEST_YEAR) {
            throw new ValueError('the year is outside what a reader reads');
        }
        $told = Limits::DEFAULTS;
        foreach ($limits as $name => $limit) {
            if (!\is_int($limit) || $limit < 0) {
                throw new ValueError('a limit is a whole number of zero or more');
            }
            $name = (string) $name;
            if (!\array_key_exists($name, $told)) {
                throw new ValueError('there is no limit ' . Text::debugQuoted($name));
            }
            $told[$name] = $limit;
        }
        $this->limits = $told;
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Statement;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use Lunarlight\Statement\Internal\Ceilings;
use SensitiveParameter;
use ValueError;

/**
 * What a reader is told besides the file: the year it is read in, which settles a two-digit year,
 * and the ceilings the file is held to.
 */
final readonly class Options
{
    /** The earliest year a reader reads in. */
    public const int EARLIEST_YEAR = -32_768;

    /** The latest year a reader reads in. */
    public const int LATEST_YEAR = 32_767;

    /**
     * Every ceiling by its name: the most bytes a file has, the most bytes a line has, the most
     * lines a file has, the most bytes a field has, the most entries a file holds, and how deep
     * the elements of an XML document are nested.
     *
     * @var array{bytes: int, line: int, lines: int, field: int, entries: int, depth: int}
     */
    public array $ceilings;

    /** What Rust's `{:?}` writes as an escape in a string. */
    private const string ESCAPED = '/["\\\\\\p{Cc}\\p{Cf}\\p{Co}\\p{Cn}\\p{Zl}\\p{Zp}\\p{Grapheme_Extend}]|(?! )\\p{Zs}/u';

    /**
     * The options of a file read in `year`, with the ceilings `ceilings` lowers or raises by name.
     * A ceiling it does not name keeps its default.
     *
     * @param array<array-key, mixed> $ceilings
     *
     * @throws ValueError for a year outside what a reader reads, a ceiling that is not a whole
     *                    number of zero or more, or one there is not
     */
    public function __construct(public int $year, #[SensitiveParameter] array $ceilings = [])
    {
        if ($year < self::EARLIEST_YEAR || $year > self::LATEST_YEAR) {
            throw new ValueError('the year is outside what a reader reads');
        }
        $told = Ceilings::DEFAULTS;
        foreach ($ceilings as $name => $limit) {
            if (!\is_int($limit) || $limit < 0) {
                throw new ValueError('a ceiling is a whole number of zero or more');
            }
            $name = (string) $name;
            if (!\array_key_exists($name, $told)) {
                throw new ValueError('there is no ceiling ' . self::quoted($name));
            }
            $told[$name] = $limit;
        }
        $this->ceilings = $told;
    }

    /**
     * `name` quoted as the Rust engine writes it in a message, which is as Rust's `{:?}` writes a
     * string: a piece that is not UTF-8 is U+FFFD, and a character that is a control, a format,
     * private, unassigned, a space other than U+0020, a separator of lines or paragraphs, or one
     * that extends the grapheme before it is its escape.
     */
    private static function quoted(string $name): string
    {
        return '"' . Pcre::replacedBy(self::ESCAPED, self::escape(...), Utf8::lossy($name)) . '"';
    }

    /** @param array<int|string, string> $character */
    private static function escape(#[SensitiveParameter] array $character): string
    {
        return match ($character[0]) {
            '"' => '\\"',
            '\\' => '\\\\',
            "\t" => '\\t',
            "\n" => '\\n',
            "\r" => '\\r',
            "\0" => '\\0',
            default => \sprintf('\\u{%x}', Utf8::ord($character[0])),
        };
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Locale\Internal;

use SensitiveParameter;

/**
 * What CLDR says of likely subtags and of aliases, from two files in `data/`.
 *
 * The files are read where they lie, and nothing in them is taken apart before it is asked
 * for: a word among sorted `key=value` words is found by halving, comparing the bytes of the
 * keys, and a language of three letters by its bit in a bitmap.
 *
 * @internal
 */
final class Cldr
{
    /** How many characters a language of three letters has in the `languages` line. */
    private const int WIDTH = 6;

    /** @var array<string, string> the words of each line, by file and kind */
    private static array $lines = [];

    /**
     * What CLDR finds likely for `key`: `und` or a language, with a script, a region or both,
     * in the case RFC 5646 recommends.
     *
     * @return array{string, string, string}|null the language, which is `und` where CLDR knows
     *                                            the script but not the language, the script
     *                                            and the region
     */
    public static function likely(#[SensitiveParameter] string $key): ?array
    {
        $three = self::three($key);
        if ($three !== null) {
            return [$key, substr($three, 0, 4), substr($three, 4)];
        }
        $found = self::find(self::line('likely', 'tags'), $key);
        if ($found === null) {
            return null;
        }
        $parts = explode('-', $found);

        return \count($parts) === 3 ? $parts : null;
    }

    /** What replaces a whole tag that is no languageId, such as `i-klingon`, asked in lower case. */
    public static function legacy(#[SensitiveParameter] string $tag): ?string
    {
        return self::find(self::line('aliases', 'legacy'), $tag);
    }

    /**
     * What replaces the subtags of a rule's type, a languageId in lower case such as `sh` or
     * `und-su`: one languageId, or for a region several, with commas between them.
     */
    public static function rule(#[SensitiveParameter] string $type): ?string
    {
        return self::find(self::line('aliases', 'rules'), $type);
    }

    /** The words of the first line of the file `name` that is about `kind`, or none. */
    public static function line(string $name, string $kind): string
    {
        if (!isset(self::$lines["{$name} {$kind}"])) {
            // A line feed before the first line makes every line start after one.
            $file = "\n" . file_get_contents(\dirname(__DIR__, 2) . "/data/{$name}.txt");
            $at = strpos($file, "\n{$kind} ");
            $start = $at === false ? \strlen($file) : $at + \strlen($kind) + 2;
            self::$lines["{$name} {$kind}"] = substr($file, $start, strcspn($file, "\n", $start));
        }

        return self::$lines["{$name} {$kind}"];
    }

    /**
     * The value of `key` among `key=value` words with spaces between them, sorted by the bytes
     * of their keys: halving the words left, from the word in the middle of them.
     */
    public static function find(string $words, #[SensitiveParameter] string $key): ?string
    {
        [$low, $high] = [0, \strlen($words)];
        while ($low < $high) {
            $middle = intdiv($low + $high, 2);
            // The last space before the middle, which a negative offset searches back from.
            $space = $middle === 0 ? false : strrpos($words, ' ', $middle - \strlen($words) - 1);
            // Where there is none, the middle is in the first of the words left.
            $start = $space === false ? $low : $space + 1;
            $end = strpos($words, ' ', $start);
            $end = $end === false ? \strlen($words) : $end;
            $word = substr($words, $start, $end - $start);
            $equals = (int) strpos($word, '=');
            $compared = strcmp(substr($word, 0, $equals), $key);
            if ($compared === 0) {
                return substr($word, $equals + 1);
            }
            if ($compared < 0) {
                $low = $end + 1;
            } else {
                $high = $start;
            }
        }

        return null;
    }

    /**
     * The script and region of a language of three letters in lower case, when its bit is set
     * in the bitmap.
     *
     * The bitmap has one bit for each word of three letters, in alphabetical order, four to a
     * hexadecimal digit, the first in its highest bit. The `languages` line holds the script
     * and the region of each language whose bit is set, in the same order, so a language's are
     * after those of the languages whose bits are set before its own.
     */
    public static function three(#[SensitiveParameter] string $language): ?string
    {
        if (preg_match('/^[a-z]{3}$/D', $language) !== 1) {
            return null;
        }
        $at = 0;
        foreach (str_split($language) as $letter) {
            $at = $at * 26 + \ord($letter) - \ord('a');
        }
        $bitmap = self::line('likely', 'languages-3');
        $own = (int) hexdec($bitmap[intdiv($at, 4)]);
        if (($own & (8 >> $at % 4)) === 0) {
            return null;
        }
        $before = substr_count(decbin($own >> (4 - $at % 4)), '1');
        foreach (count_chars(substr($bitmap, 0, intdiv($at, 4)), 1) as $byte => $count) {
            $before += $count * substr_count(decbin((int) hexdec(\chr($byte))), '1');
        }

        return substr(self::line('likely', 'languages'), $before * self::WIDTH, self::WIDTH);
    }
}

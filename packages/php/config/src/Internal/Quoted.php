<?php

declare(strict_types=1);

namespace Lunarlight\Config\Internal;

use Lunarlight\Bytes\Pcre;
use Lunarlight\Config\DotenvValue;
use SensitiveParameter;

/**
 * A value as an environment file spells it, and the value it spells, as the Rust crate reads and
 * writes it.
 *
 * Compose reads this file and expands `$NAME` and `${NAME}` in every value that is not single-
 * quoted. A value is therefore written so that Compose reads back exactly that value, and read the
 * way Compose reads it. A value in double quotes takes the backslash escapes `\\`, `\"` and `\$` and
 * the control characters `\a`, `\b`, `\f`, `\n`, `\r`, `\t` and `\v`, and `$$` stands for one `$`;
 * any other backslash is itself. A value in single quotes is taken as written apart from `\'`.
 * Either may go on over several lines, up to its closing quote. An unquoted value ends at ` #` and
 * loses the white space before it, and `$$` stands for one `$` there too.
 *
 * @internal
 */
final class Quoted
{
    private const array ESCAPES = [
        '\\' => '\\', '$' => '$$', 'a' => "\x07", 'b' => "\x08", 'f' => "\x0C", 'n' => "\n", 'r' => "\r",
        't' => "\t", 'v' => "\x0B",
    ];

    /** What a reference's name begins with, after its `$`: `{`, an ASCII letter or `_`. */
    private const string NAME_STARTS = '{_ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';

    /**
     * The value as it is written into the file: as it is where it holds nothing but letters, digits
     * and `_-./:@+,=%~`, and otherwise in double quotes with every `\`, `"` and `$` escaped, and
     * `\n` and `\r` written as their escapes so that the value stays on its line.
     */
    public static function written(#[SensitiveParameter] string $value): string
    {
        if (preg_match('/^[A-Za-z0-9_\-.\/:@+,=%~]*$/D', $value) === 1) {
            return $value;
        }

        return '"' . strtr($value, ['\\' => '\\\\', '"' => '\\"', '$' => '\\$', "\n" => '\\n', "\r" => '\\r']) . '"';
    }

    /**
     * The value of a quoted setting whose quote is at byte `at` of `text`, and the byte its closing
     * quote is at: null where `at` holds no quote, or no quote closes it.
     *
     * @return array{DotenvValue, int}|null
     */
    public static function closed(#[SensitiveParameter] string $text, int $at): ?array
    {
        $quote = $text[$at] ?? '';
        if ($quote !== '"' && $quote !== "'") {
            return null;
        }
        $inside = '';
        $escaping = false;
        $length = \strlen($text);
        for ($index = $at + 1; $index < $length; $index++) {
            $byte = $text[$index];
            if ($byte === $quote && !$escaping) {
                if ($quote === "'") {
                    return [new DotenvValue($inside, false), $index];
                }
                $escaped = self::escapes($inside);

                return [new DotenvValue(str_replace('$$', '$', $escaped), self::refers($escaped)), $index];
            }
            if ($escaping) {
                $escaping = false;
                $inside .= ($byte === $quote ? '' : '\\') . $byte;
            } elseif ($byte === '\\') {
                $escaping = true;
            } else {
                $inside .= $byte;
            }
        }

        return null;
    }

    /**
     * The value of a setting whose text after its `=` is `raw` and holds no quoted value. An opening
     * quote nothing closes is kept as written.
     */
    public static function unquoted(#[SensitiveParameter] string $raw): DotenvValue
    {
        $text = ltrim($raw, " \t");
        if (str_starts_with($text, '"') || str_starts_with($text, "'")) {
            return new DotenvValue($text, false);
        }
        $cut = strpos($text, ' #');
        $value = rtrim($cut === false ? $text : substr($text, 0, $cut), " \t\r\x0B\x0C");

        return new DotenvValue(str_replace('$$', '$', $value), self::refers($value));
    }

    /** The escapes a double-quoted value takes, with `\$` kept as the `$$` that stands for one `$`. */
    private static function escapes(#[SensitiveParameter] string $inside): string
    {
        return Pcre::replacedBy(
            '/\\\\(.)/s',
            static fn(#[SensitiveParameter] array $escape): string => self::ESCAPES[$escape[1]] ?? $escape[0],
            $inside,
        );
    }

    /**
     * Whether Compose expands a reference: a `$` that is not one of a `$$`, before `{`, a letter or
     * `_`. The `$$` pair from the left, so a run of `$` refers where its length is odd and what
     * follows it can begin a name. Each run is measured, where a pattern that repeats the pair
     * takes a frame of PCRE's stack for each and gives up on a run of some ten thousands.
     */
    private static function refers(#[SensitiveParameter] string $value): bool
    {
        $at = 0;
        while (($run = strpos($value, '$', $at)) !== false) {
            $length = strspn($value, '$', $run);
            $at = $run + $length;
            if ($length % 2 === 1 && strspn($value, self::NAME_STARTS, $at, 1) === 1) {
                return true;
            }
        }

        return false;
    }
}

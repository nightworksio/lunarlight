<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Redact\Keys;
use Lunarlight\Redact\Shape;
use SensitiveParameter;

/**
 * Whether what stands where a value is expected is one.
 *
 * @internal
 */
final class Words
{
    /** The fewest characters of a password that is told by how it reads. Less is the
     * `app1:app1` of a container's user, and the `2nd` of a second pass. */
    public const int SHORTEST_PASSWORD = 8;

    /** A place for a value, and not one: `$TOKEN`, `{token}`, `<token>`, `***`. */
    public const string PLACE = '^(?:\$\{?[A-Z_][A-Z0-9_]*\}?|\{+[A-Za-z_. ]*\}*|<[A-Za-z_ -]+>|%s|\*+|[|>][+-]?)$';

    /** Words that say something about a value and are none, and the schemes that stand
     * before one. */
    public const array ABOUT = [
        'none', 'null', 'nil', 'undefined', 'true', 'false', 'missing', 'required', 'optional',
        'invalid', 'expired', 'empty', 'unset', 'string', 'str', '&str', 'bearer', 'basic',
    ];

    /** The longest key there is. What is before that belongs to something else. */
    public const int LONGEST_NAME = 64;

    /**
     * Whether what is in `line` from `start` to `end` is a value, and neither a place for
     * one, nor a word about one, nor nothing.
     */
    public static function real(#[SensitiveParameter] string $line, int $start, int $end): bool
    {
        if ($end - $start > Scan::LOOK) {
            return true;
        }
        $text = substr($line, $start, $end - $start);
        // `password=None):` is a parameter that has no value by default.
        $about = \in_array(strtolower(rtrim($text, '),:;]')), self::ABOUT, true);

        return $text !== '' && !$about && preg_match('/' . self::PLACE . '/D', $text) !== 1;
    }

    /** Whether `word` reads as a random value. What is longer than any word is one. */
    public static function random(#[SensitiveParameter] string $word): bool
    {
        return \strlen($word) > Scan::LOOK || preg_match('/' . Shape::RANDOM . '/', $word) !== 0;
    }

    /**
     * Which of `keys` the name is that stands in `text` from `start` to its end, and the
     * name.
     *
     * An escape before a name is not part of it: in a literal `\npassword=` the `n` is
     * none of its letters, and neither is the `26` of `%26token=`.
     *
     * @return ?array{int, string}
     */
    public static function key(#[SensitiveParameter] string $text, Keys $keys, int $start = 0): ?array
    {
        $name = substr($text, max($start, \strlen($text) - self::LONGEST_NAME));
        // How long the escape is. Where the name is no longer, nothing is left of it after
        // the escape, and nothing is no key.
        $escape = match ($start === 0 ? '' : $text[$start - 1]) {
            '\\' => match ($name[0] ?? '') {
                'n', 'r', 't' => 1,
                'u' => 5,
                default => null,
            },
            '%' => 2,
            default => null,
        };
        foreach ($escape === null ? [$name] : [substr($name, $escape), $name] as $name) {
            $key = $keys->position($name);
            if ($key !== null && Utf8::is($name)) {
                return [$key, $name];
            }
        }

        return null;
    }
}

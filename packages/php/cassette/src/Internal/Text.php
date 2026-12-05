<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * Text as the Rust crate reads it, which every implementation of the format reads alike: its
 * spaces are Unicode's White_Space, and its comparisons of names ignore the case of ASCII alone.
 *
 * A PHP string is bytes, and a header of a client may hold some that are no UTF-8. So the spaces
 * are read byte by byte, and a text that is no UTF-8 is read as far as it is.
 *
 * @internal
 */
final class Text
{
    /** A character of Unicode's White_Space, as the bytes of its UTF-8. */
    private const string SPACE = '(?:[\x09-\x0D\x20]|\xC2[\x85\xA0]|\xE1\x9A\x80|\xE2\x80[\x80-\x8A\xA8\xA9\xAF]'
        . '|\xE2\x81\x9F|\xE3\x80\x80)';

    /**
     * Each piece that is no UTF-8, and as much of it as could have begun a character: the pieces
     * Rust's lossy reading replaces, each with one U+FFFD.
     */
    private const string NOT_UTF8 = '/(?:[\x00-\x7F]++|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|\xED[\x80-\x9F][\x80-\xBF]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})++(*SKIP)(*FAIL)'
        . '|\xE0[\xA0-\xBF]|\xED[\x80-\x9F]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]?'
        . '|[\xF1-\xF3][\x80-\xBF]{1,2}|\xF4[\x80-\x8F][\x80-\xBF]?|[\x80-\xFF]/';

    /** Whether `text` is UTF-8. */
    public static function isUtf8(#[SensitiveParameter] string $text): bool
    {
        return preg_match('//u', $text) === 1;
    }

    /** `text` as UTF-8, with each piece that is not as U+FFFD. */
    public static function valid(#[SensitiveParameter] string $text): string
    {
        return self::isUtf8($text) ? $text : (string) preg_replace(self::NOT_UTF8, "\u{FFFD}", $text);
    }

    /** How many bytes the space at `at` in `text` takes, or 0 where there is none. */
    public static function spaceAt(#[SensitiveParameter] string $text, int $at): int
    {
        return preg_match('/\G' . self::SPACE . '/', $text, $found, 0, $at) === 1 ? \strlen($found[0]) : 0;
    }

    /** `text` without the spaces before it. */
    public static function trimStart(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace('/\A' . self::SPACE . '+/', '', $text);
    }

    /**
     * `text` without the spaces after it. Read from the end, because a pattern that is anchored
     * there is tried at every place a run of spaces starts.
     */
    public static function trimEnd(#[SensitiveParameter] string $text): string
    {
        $end = \strlen($text);
        while ($end > 0) {
            $length = self::spaceBefore($text, $end);
            if ($length === 0) {
                break;
            }
            $end -= $length;
        }

        return substr($text, 0, $end);
    }

    /** `text` without the spaces around it. */
    public static function trim(#[SensitiveParameter] string $text): string
    {
        return self::trimEnd(self::trimStart($text));
    }

    /** Whether `one` and `other` are the same text, whatever the case of their ASCII letters. */
    public static function sameName(#[SensitiveParameter] string $one, #[SensitiveParameter] string $other): bool
    {
        return strtolower($one) === strtolower($other);
    }

    /** How many bytes the space that ends at `end` takes, or 0 where none does. */
    private static function spaceBefore(#[SensitiveParameter] string $text, int $end): int
    {
        foreach ([1, 2, 3] as $length) {
            if ($end >= $length && self::spaceAt(substr($text, $end - $length, $length), 0) === $length) {
                return $length;
            }
        }

        return 0;
    }
}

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
    /** The characters of Unicode's White_Space in ASCII. */
    private const string ASCII_SPACES = "\t\n\x0B\x0C\r ";

    /** The characters of Unicode's White_Space past ASCII, as the bytes of their UTF-8. */
    private const array SPACES = [
        "\u{85}" => true, "\u{A0}" => true, "\u{1680}" => true, "\u{2000}" => true, "\u{2001}" => true,
        "\u{2002}" => true, "\u{2003}" => true, "\u{2004}" => true, "\u{2005}" => true, "\u{2006}" => true,
        "\u{2007}" => true, "\u{2008}" => true, "\u{2009}" => true, "\u{200A}" => true, "\u{2028}" => true,
        "\u{2029}" => true, "\u{202F}" => true, "\u{205F}" => true, "\u{3000}" => true,
    ];

    /** How many bytes the space at `at` in `text` takes, or 0 where there is none. */
    public static function spaceAt(#[SensitiveParameter] string $text, int $at): int
    {
        if (strspn($text, self::ASCII_SPACES, $at, 1) === 1) {
            return 1;
        }
        foreach ([2, 3] as $length) {
            if (isset(self::SPACES[substr($text, $at, $length)])) {
                return $length;
            }
        }

        return 0;
    }

    /** How many bytes the space that ends at `end` in `text` takes, or 0 where there is none. */
    public static function spaceBefore(#[SensitiveParameter] string $text, int $end): int
    {
        if ($end > 0 && strspn($text, self::ASCII_SPACES, $end - 1, 1) === 1) {
            return 1;
        }
        foreach ([2, 3] as $length) {
            if ($end >= $length && isset(self::SPACES[substr($text, $end - $length, $length)])) {
                return $length;
            }
        }

        return 0;
    }

    /**
     * `text` without the spaces before it. The spaces are stepped over one at a time: a pattern
     * that repeats a space of one, two or three bytes takes a frame of PCRE's stack for each, and
     * gives up on a run of some thousands.
     */
    public static function trimStart(#[SensitiveParameter] string $text): string
    {
        $at = 0;
        while (($length = self::spaceAt($text, $at)) > 0) {
            $at += $length;
        }

        return substr($text, $at);
    }

    /** `text` without the spaces after it, stepped over from the end as {@see Text::trimStart} does. */
    public static function trimEnd(#[SensitiveParameter] string $text): string
    {
        $end = \strlen($text);
        while (($length = self::spaceBefore($text, $end)) > 0) {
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
}

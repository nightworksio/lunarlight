<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Text as Unicode;
use SensitiveParameter;

/**
 * Text as the Rust crate reads it, which every implementation of the format reads alike: its
 * spaces are Unicode's White_Space, and its comparisons of names ignore the case of ASCII alone.
 *
 * A PHP string is bytes, and a header of a client may hold some that are no UTF-8. So a space is
 * read as the bytes of each width a character of White_Space has, one, two or three, the
 * shortest first, and a text that is no UTF-8 is read as far as it is.
 *
 * @internal
 */
final class Text
{
    /** How many bytes the space at `at` in `text` takes, or 0 where there is none. */
    public static function spaceAt(#[SensitiveParameter] string $text, int $at): int
    {
        foreach ([1, 2, 3] as $length) {
            if (Unicode::white(substr($text, $at, $length))) {
                return $length;
            }
        }

        return 0;
    }

    /** How many bytes the space that ends at `end` in `text` takes, or 0 where there is none. */
    public static function spaceBefore(#[SensitiveParameter] string $text, int $end): int
    {
        foreach ([1, 2, 3] as $length) {
            if ($end >= $length && Unicode::white(substr($text, $end - $length, $length))) {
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

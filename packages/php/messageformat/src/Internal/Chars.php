<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * The characters of UTF-8 text, and what each is to a message.
 *
 * @internal
 */
final class Chars
{
    /**
     * The code points of `text`, which is UTF-8.
     *
     * @return list<int>
     */
    public static function points(#[SensitiveParameter] string $text): array
    {
        $points = [];
        $length = \strlen($text);
        for ($at = 0; $at < $length; $at += self::width($text[$at])) {
            $points[] = self::point($text, $at);
        }

        return $points;
    }

    /** @param list<int> $points */
    public static function text(#[SensitiveParameter] array $points): string
    {
        return implode('', Lists::map(self::chr(...), $points));
    }

    /** How many bytes the character that starts with `lead` has. */
    public static function width(#[SensitiveParameter] string $lead): int
    {
        $byte = \ord($lead);

        return match (true) {
            $byte < 0xC0 => 1,
            $byte < 0xE0 => 2,
            $byte < 0xF0 => 3,
            default => 4,
        };
    }

    /** The code point of the character at `at` in `text`. */
    public static function point(#[SensitiveParameter] string $text, int $at): int
    {
        $byte = \ord($text[$at]);
        $width = self::width($text[$at]);
        if ($width === 1) {
            return $byte;
        }
        $point = $byte & match ($width) {
            2 => 0x1F,
            3 => 0x0F,
            default => 0x07,
        };
        for ($next = 1; $next < $width; ++$next) {
            $point = ($point << 6) | (\ord($text[$at + $next]) & 0x3F);
        }

        return $point;
    }

    /** The UTF-8 bytes of the code point `point`. */
    private static function chr(int $point): string
    {
        return match (true) {
            $point < 0x80 => \chr($point),
            $point < 0x800 => \chr(0xC0 | $point >> 6) . \chr(0x80 | $point & 0x3F),
            $point < 0x10000 => \chr(0xE0 | $point >> 12) . \chr(0x80 | $point >> 6 & 0x3F)
                . \chr(0x80 | $point & 0x3F),
            default => \chr(0xF0 | $point >> 18) . \chr(0x80 | $point >> 12 & 0x3F)
                . \chr(0x80 | $point >> 6 & 0x3F) . \chr(0x80 | $point & 0x3F),
        };
    }

    /** Marks that only say in which direction to read. */
    public static function isBidi(int $point): bool
    {
        return $point === 0x61C || $point === 0x200E || $point === 0x200F || ($point >= 0x2066 && $point <= 0x2069);
    }

    /** The white space of MF2. */
    public static function isSpace(int $point): bool
    {
        return $point === 0x20 || $point === 0x09 || $point === 0x0D || $point === 0x0A || $point === 0x3000;
    }

    /** Unicode's White_Space, which is Rust's `char::is_whitespace`. */
    public static function isWhitespace(int $point): bool
    {
        return ($point >= 0x09 && $point <= 0x0D) || $point === 0x20 || $point === 0x85 || $point === 0xA0
            || $point === 0x1680 || ($point >= 0x2000 && $point <= 0x200A) || $point === 0x2028
            || $point === 0x2029 || $point === 0x202F || $point === 0x205F || $point === 0x3000;
    }

    /** Whether a name may start with it. */
    public static function startsName(int $point): bool
    {
        if ($point === 0x2B || $point === 0x5F) {
            return true;
        }
        if ($point <= 0xA0) {
            return ($point >= 0x41 && $point <= 0x5A) || ($point >= 0x61 && $point <= 0x7A);
        }
        if (
            $point === 0x61C || $point === 0x1680 || ($point >= 0x2000 && $point <= 0x200A)
            || $point === 0x200E || $point === 0x200F || ($point >= 0x2028 && $point <= 0x202F)
            || $point === 0x205F || ($point >= 0x2066 && $point <= 0x2069) || $point === 0x3000
            || ($point >= 0xFDD0 && $point <= 0xFDEF)
        ) {
            return false;
        }

        // The last two of every plane are not characters.
        return ($point & 0xFFFE) !== 0xFFFE;
    }

    /** Whether it may be in a name, or in a value without quotes. */
    public static function inName(int $point): bool
    {
        return self::startsName($point) || ($point >= 0x30 && $point <= 0x39) || $point === 0x2D || $point === 0x2E;
    }

    public static function isDigit(int $point): bool
    {
        return $point >= 0x30 && $point <= 0x39;
    }

    /** `text` without Unicode's white space at either end, as Rust's `str::trim`. */
    public static function trim(#[SensitiveParameter] string $text): string
    {
        $points = self::points($text);
        while ($points !== [] && self::isWhitespace($points[0])) {
            array_shift($points);
        }
        while ($points !== [] && self::isWhitespace($points[\count($points) - 1])) {
            array_pop($points);
        }

        return self::text($points);
    }
}

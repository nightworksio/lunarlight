<?php

declare(strict_types=1);

namespace Lunarlight\Doctor\Internal;

use SensitiveParameter;

/**
 * Text as UTF-8, which is what a report is written in.
 *
 * @internal
 */
final class Utf8
{
    /**
     * Each piece that is no UTF-8, and as much of it as could have begun a character. PHP's own
     * functions replace pieces of other lengths, or need an extension.
     *
     * Each attempt steps over one character, or one run of ASCII, and no more. PCRE counts the
     * steps of one attempt against `pcre.backtrack_limit`, so an attempt that stepped over every
     * valid character at once would fail on a long text, and the text would be lost.
     */
    private const string NOT_UTF8 = '/(?:[\x00-\x7F]++|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|\xED[\x80-\x9F][\x80-\xBF]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})(*SKIP)(*FAIL)'
        . '|\xE0[\xA0-\xBF]|\xED[\x80-\x9F]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]?'
        . '|[\xF1-\xF3][\x80-\xBF]{1,2}|\xF4[\x80-\x8F][\x80-\xBF]?|[\x80-\xFF]/';

    /** `text`, with each piece that is not UTF-8 replaced by U+FFFD. */
    public static function valid(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace(self::NOT_UTF8, "\u{FFFD}", $text);
    }

    /** The code point of the one character `character` is. */
    public static function ord(#[SensitiveParameter] string $character): int
    {
        $bytes = array_map(\ord(...), str_split($character));
        $point = $bytes[0] - [0, 0xC0, 0xE0, 0xF0][\count($bytes) - 1];
        foreach (\array_slice($bytes, 1) as $byte) {
            $point = ($point << 6) + $byte - 0x80;
        }

        return $point;
    }
}

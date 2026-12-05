<?php

declare(strict_types=1);

namespace Lunarlight\Problem\Internal;

use SensitiveParameter;

/**
 * Text read as Unicode reads it.
 *
 * @internal
 */
final class Text
{
    /**
     * Each piece that is no UTF-8, and as much of it as could have begun a character. PHP's own
     * functions replace pieces of other lengths, or need an extension.
     */
    private const string NOT_UTF8 = '/(?:[\x00-\x7F]++|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|\xED[\x80-\x9F][\x80-\xBF]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})++(*SKIP)(*FAIL)'
        . '|\xE0[\xA0-\xBF]|\xED[\x80-\x9F]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]?'
        . '|[\xF1-\xF3][\x80-\xBF]{1,2}|\xF4[\x80-\x8F][\x80-\xBF]?|[\x80-\xFF]/';

    /** `text` as UTF-8, with each piece that is not replaced by U+FFFD. */
    public static function valid(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace(self::NOT_UTF8, "\u{FFFD}", $text);
    }

    /** `text` without the white space of Unicode around it. */
    public static function trimmed(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace('/^\p{White_Space}+|\p{White_Space}+$/uD', '', $text);
    }

    /** @return list<string> the words of `text`, between runs of the white space of Unicode */
    public static function words(#[SensitiveParameter] string $text): array
    {
        $words = preg_split('/\p{White_Space}+/u', $text, flags: PREG_SPLIT_NO_EMPTY);

        return \is_array($words) ? $words : [];
    }

    /** @return array{string, string}|null what stands before the first `separator` and after it */
    public static function cut(#[SensitiveParameter] string $text, string $separator): ?array
    {
        $at = strpos($text, $separator);

        return $at === false ? null : [substr($text, 0, $at), substr($text, $at + \strlen($separator))];
    }
}

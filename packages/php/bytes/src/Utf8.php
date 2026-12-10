<?php

declare(strict_types=1);

namespace Lunarlight\Bytes;

use SensitiveParameter;

/**
 * Bytes read as UTF-8, the way Rust's lossy reading and a `TextDecoder` read them, so that
 * every language shows the same text for the same bytes.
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
     * valid character at once gives up on a long text.
     */
    private const string NOT_UTF8 = '/(?:[\x00-\x7F]++|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
        . '|\xED[\x80-\x9F][\x80-\xBF]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xF0[\x90-\xBF][\x80-\xBF]{2}'
        . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})(*SKIP)(*FAIL)'
        . '|\xE0[\xA0-\xBF]|\xED[\x80-\x9F]|[\xE1-\xEC\xEE\xEF][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]?'
        . '|[\xF1-\xF3][\x80-\xBF]{1,2}|\xF4[\x80-\x8F][\x80-\xBF]?|[\x80-\xFF]/';

    /** What stands for a piece that could not be read: U+FFFD. */
    public const string REPLACEMENT = "\u{FFFD}";

    /** Whether `bytes` are UTF-8. */
    public static function is(#[SensitiveParameter] string $bytes): bool
    {
        return preg_match('//u', $bytes) === 1;
    }

    /**
     * `bytes` as UTF-8, with each piece that is none replaced by U+FFFD.
     *
     * @throws PcreFailed
     */
    public static function lossy(#[SensitiveParameter] string $bytes): string
    {
        return self::is($bytes) ? $bytes : Pcre::replaced(self::NOT_UTF8, self::REPLACEMENT, $bytes);
    }

    /**
     * How many bytes at the start of `bytes` are UTF-8: where the first piece that is none starts,
     * as Rust's `Utf8Error::valid_up_to` counts them, or all of them where every one is.
     *
     * @throws PcreFailed
     */
    public static function validUpTo(#[SensitiveParameter] string $bytes): int
    {
        return Pcre::at(self::NOT_UTF8, $bytes) ?? \strlen($bytes);
    }

    /**
     * At most the first `most` characters of `text`, which is UTF-8, each a Unicode scalar value
     * as Rust counts one. Only those characters are read apart.
     *
     * @param int<0, max> $most
     *
     * @throws PcreFailed
     */
    public static function first(#[SensitiveParameter] string $text, int $most): string
    {
        // A text has no more characters than bytes. Each piece but the last is one character, and
        // where there are as many as asked for, the last is the rest, which is cut away.
        $asked = min($most, \strlen($text)) + 1;
        $pieces = Pcre::firstPieces('//u', $text, $asked);

        return \count($pieces) === $asked ? substr($text, 0, -\strlen($pieces[$asked - 1])) : $text;
    }

    /** The code point of the one character of UTF-8 that `character` is. */
    public static function ord(#[SensitiveParameter] string $character): int
    {
        $bytes = Lists::map(\ord(...), str_split($character));
        $point = $bytes[0] - [0, 0xC0, 0xE0, 0xF0][\count($bytes) - 1];
        foreach (\array_slice($bytes, 1) as $byte) {
            $point = ($point << 6) + $byte - 0x80;
        }

        return $point;
    }

    /**
     * The character of code point `point`, in UTF-8: one byte below 0x80, two below 0x800, three
     * below 0x10000 and four above. A surrogate, which is no character, is written as its three
     * bytes, which no text of UTF-8 holds.
     */
    public static function chr(int $point): string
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
}

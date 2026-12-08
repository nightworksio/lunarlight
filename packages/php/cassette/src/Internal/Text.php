<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use Lunarlight\Bytes\Pcre;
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

    /** A character of Unicode's White_Space, as the bytes of its UTF-8 from the last to the first. */
    private const string SPACE_BACKWARDS = '(?:[\x09-\x0D\x20]|[\x85\xA0]\xC2|\x80\x9A\xE1'
        . '|[\x80-\x8A\xA8\xA9\xAF]\x80\xE2|\x9F\x81\xE2|\x80\x80\xE3)';

    /** How many bytes the space at `at` in `text` takes, or 0 where there is none. */
    public static function spaceAt(#[SensitiveParameter] string $text, int $at): int
    {
        return preg_match('/\G' . self::SPACE . '/', $text, $found, 0, $at) === 1 ? \strlen($found[0]) : 0;
    }

    /** `text` without the spaces before it. */
    public static function trimStart(#[SensitiveParameter] string $text): string
    {
        return Pcre::replaced('/\A' . self::SPACE . '+/', '', $text);
    }

    /**
     * `text` without the spaces after it. Read from the end, as the text backwards, because a
     * pattern that is anchored at the end is tried at every place a run of spaces starts. At each
     * place, a space of one byte is taken before one of two, and that before one of three.
     */
    public static function trimEnd(#[SensitiveParameter] string $text): string
    {
        return strrev(Pcre::replaced('/\A' . self::SPACE_BACKWARDS . '++/', '', strrev($text)));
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

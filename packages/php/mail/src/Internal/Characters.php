<?php

declare(strict_types=1);

namespace Lunarlight\Mail\Internal;

use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * Text read character by character as the Rust crate reads it: a control is Unicode's `Cc`, white
 * space is Unicode's `White_Space`, and text that is no UTF-8 is read with each piece that is none
 * replaced, as Rust reads bytes it is handed.
 *
 * @internal
 */
final class Characters
{
    /** The printable ASCII an atom holds besides letters and digits (RFC 5322 §3.2.3, `atext`). */
    public const string ATEXT = "!#$%&'*+-/=?^_`{|}~";

    /** `text` as UTF-8, each piece that is none replaced by U+FFFD. */
    public static function text(#[SensitiveParameter] string $text): string
    {
        return Utf8::lossy($text);
    }

    /**
     * The characters of `text`, which is UTF-8.
     *
     * @return list<string>
     */
    public static function of(#[SensitiveParameter] string $text): array
    {
        $characters = preg_split('//u', $text, -1, PREG_SPLIT_NO_EMPTY);

        return $characters === false ? [] : $characters;
    }

    /** Whether `text`, which is UTF-8, holds a control character. */
    public static function control(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/\p{Cc}/u', $text) === 1;
    }

    /** Whether `text`, which is UTF-8, holds white space. */
    public static function whitespace(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/\p{White_Space}/u', $text) === 1;
    }

    /** Whether `character` is a letter or a digit of ASCII. */
    public static function alphanumeric(#[SensitiveParameter] string $character): bool
    {
        return preg_match('/^[A-Za-z0-9]$/D', $character) === 1;
    }

    /**
     * Whether `character` is a format character that hides or reorders text, so that what is
     * written reads as something it is not, such as a right-to-left override that shows
     * `gpj.exe` as `exe.jpg`.
     */
    public static function hides(#[SensitiveParameter] string $character): bool
    {
        $point = Utf8::ord($character);

        return $point === 0xAD || $point === 0x61C || $point === 0x180E
            || ($point >= 0x200B && $point <= 0x200F)
            || ($point >= 0x202A && $point <= 0x202E)
            || ($point >= 0x2060 && $point <= 0x206F)
            || $point === 0xFEFF
            || ($point >= 0xFFF9 && $point <= 0xFFFB)
            || ($point >= 0xE0000 && $point <= 0xE007F);
    }

    /** Whether `text` is printable ASCII, a space among it. */
    public static function printable(#[SensitiveParameter] string $text): bool
    {
        return preg_match('/^[\x20-\x7E]*$/D', $text) === 1;
    }

    /**
     * Whether `text` is printable ASCII holding nothing a reader decodes as an encoded-word
     * (RFC 2047 §5: "it may be necessary to encode ordinary text that looks like an
     * encoded-word").
     */
    public static function plain(#[SensitiveParameter] string $text): bool
    {
        return self::printable($text) && !str_contains($text, '=?');
    }

    /**
     * Whether `text` is a host name: labels of letters, digits and hyphens, none starting or
     * ending with a hyphen, joined by single dots (RFC 1123 §2.1, RFC 5321 §4.1.2 `Domain`).
     */
    public static function hostName(#[SensitiveParameter] string $text): bool
    {
        foreach (explode('.', $text) as $label) {
            if (preg_match('/^(?!-)[A-Za-z0-9-]{1,63}(?<!-)$/D', $label) !== 1) {
                return false;
            }
        }

        return true;
    }

    /**
     * Whether `text`, which is UTF-8, is a dot-atom: runs of `atext`, and where `utf8` says so of
     * characters beyond ASCII, joined by single dots (RFC 5322 §3.2.3, RFC 6532 §3.2).
     */
    public static function dotAtom(#[SensitiveParameter] string $text, bool $utf8): bool
    {
        foreach (explode('.', $text) as $run) {
            if ($run === '') {
                return false;
            }
            foreach (self::of($run) as $character) {
                $allowed = self::alphanumeric($character)
                    || (\strlen($character) === 1 && str_contains(self::ATEXT, $character))
                    || ($utf8 && self::beyondAscii($character));
                if (!$allowed) {
                    return false;
                }
            }
        }

        return true;
    }

    /**
     * Whether `character` is beyond ASCII and written in a local part: no control, space, or
     * format character that hides or reorders text, so an address reads as what it is.
     */
    private static function beyondAscii(#[SensitiveParameter] string $character): bool
    {
        return \strlen($character) > 1
            && !self::control($character)
            && !self::whitespace($character)
            && !self::hides($character);
    }
}

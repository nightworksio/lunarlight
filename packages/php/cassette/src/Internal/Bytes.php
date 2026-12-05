<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use SensitiveParameter;

/**
 * Bytes, and the ways a cassette writes them: Base64, the encoding of a form, and a character
 * as UTF-8.
 *
 * @internal
 */
final class Bytes
{
    /**
     * The bytes the standard Base64 `text` holds, or null where it is not written exactly as an
     * encoder writes it: padded, without a space, and with no bit left over that is set. PHP's
     * own strict reading takes all three.
     */
    public static function fromBase64(#[SensitiveParameter] string $text): ?string
    {
        $bytes = base64_decode($text, true);

        return $bytes !== false && base64_encode($bytes) === $text ? $bytes : null;
    }

    /**
     * `text` as a form writes a value: a space as `+`, and every byte that is no letter, digit
     * or one of `*-._` as `%2F`.
     */
    public static function formEncoded(#[SensitiveParameter] string $text): string
    {
        return str_replace('%2A', '*', urlencode($text));
    }

    /**
     * The pairs of the query or the form `text`, decoded, with what is no UTF-8 as U+FFFD.
     *
     * @return list<array{string, string}>
     */
    public static function formPairs(#[SensitiveParameter] string $text): array
    {
        $pairs = [];
        foreach (explode('&', $text) as $pair) {
            if ($pair === '') {
                continue;
            }
            $at = strpos($pair, '=');
            $pairs[] = $at === false
                ? [self::formDecoded($pair), '']
                : [self::formDecoded(substr($pair, 0, $at)), self::formDecoded(substr($pair, $at + 1))];
        }

        return $pairs;
    }

    /** The character `code` as UTF-8, or null where it is none. */
    public static function character(?int $code): ?string
    {
        return match (true) {
            $code === null, $code < 0, $code > 0x10FFFF, $code >= 0xD800 && $code <= 0xDFFF => null,
            $code < 0x80 => \chr($code),
            $code < 0x800 => \chr(0xC0 | ($code >> 6)) . self::continued($code, 0),
            $code < 0x10000 => \chr(0xE0 | ($code >> 12)) . self::continued($code, 6) . self::continued($code, 0),
            default => \chr(0xF0 | ($code >> 18)) . self::continued($code, 12) . self::continued($code, 6)
                . self::continued($code, 0),
        };
    }

    /** The number the hexadecimal `digits` write, or null where one is no digit. */
    public static function hex(#[SensitiveParameter] string $digits): ?int
    {
        return preg_match('/\A[0-9A-Fa-f]*\z/', $digits) === 1 ? (int) hexdec('0' . $digits) : null;
    }

    /** The byte that carries the six bits of `code` from `shift` on, after the first. */
    private static function continued(int $code, int $shift): string
    {
        return \chr(0x80 | (($code >> $shift) & 0x3F));
    }

    /** `text` with `+` as a space and each `%2F` as its byte, read as UTF-8. */
    private static function formDecoded(#[SensitiveParameter] string $text): string
    {
        return Text::valid(rawurldecode(str_replace('+', ' ', $text)));
    }
}

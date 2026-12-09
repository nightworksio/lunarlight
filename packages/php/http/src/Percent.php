<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Utf8;
use SensitiveParameter;

/**
 * Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
 * writes and reads it: one encoder and two decoders, so that every part of a URL is written and
 * read alike.
 *
 * {@see Percent::encode()} keeps the unreserved characters and the ones it is told to, and escapes
 * every other byte in upper-case hex, and {@see Percent::form()} writes a value as a form does.
 * {@see Percent::decode()} is lenient, for a text a service wrote, and reads a `%` that is no
 * escape as itself; {@see Percent::decodeText()} is strict, for a value that has to mean one thing,
 * and refuses that `%` and bytes that are no UTF-8. Neither reads `+` as a space: that is a form's
 * rule, not a URL's.
 */
final class Percent
{
    /** The unreserved characters (RFC 3986, section 2.3), which mean the same escaped or not. */
    public const string UNRESERVED = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~';

    /**
     * What a form keeps, as the WHATWG URL standard writes `application/x-www-form-urlencoded`:
     * letters, digits and `*-._`, and not `~`. A form writes a space as `+`, which is the caller's
     * to do: the encoder escapes it.
     */
    public const string FORM = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789*-._';

    /**
     * `bytes` with every byte but the characters of `base`, the unreserved ones or a form's, and the
     * ASCII characters of `kept` written as `%` and two upper-case hexadecimal digits. A `%` in
     * `base` or `kept` is not kept, as it would read as the start of an escape, and nor is a byte past
     * ASCII, which is no character of a URL.
     */
    public static function encode(
        #[SensitiveParameter]
        string $bytes,
        #[SensitiveParameter]
        string $kept = '',
        #[SensitiveParameter]
        string $base = self::UNRESERVED,
    ): string {
        $kept = Pcre::replaced('/[^\x00-\x24\x26-\x7F]/', '', "{$base}{$kept}");
        $encoded = '';
        $length = \strlen($bytes);
        for ($at = 0; $at < $length; $at += $run === 0 ? 1 : $run) {
            $run = strspn($bytes, $kept, $at);
            $encoded .= $run === 0 ? \sprintf('%%%02X', \ord($bytes[$at])) : substr($bytes, $at, $run);
        }

        return $encoded;
    }

    /**
     * `bytes` as a form writes a value, as the WHATWG URL standard writes
     * `application/x-www-form-urlencoded`: what {@see Percent::FORM} keeps as it is, a space as `+`,
     * and every other byte escaped, a `+` among them.
     */
    public static function form(#[SensitiveParameter] string $bytes): string
    {
        return implode('+', Lists::map(
            static fn(#[SensitiveParameter] string $part): string => self::encode($part, '', self::FORM),
            explode(' ', $bytes),
        ));
    }

    /**
     * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
     * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
     */
    public static function decode(#[SensitiveParameter] string $text): string
    {
        return Pcre::replacedBy(
            '/%([0-9A-Fa-f]{2})/',
            static fn(#[SensitiveParameter] array $escape): string => \chr((int) hexdec($escape[1])),
            $text,
        );
    }

    /**
     * The text `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
     * they name.
     *
     * @throws PercentError at a `%` without two hexadecimal digits after it, or at the first byte of
     *                      the text whose decoding is no UTF-8
     */
    public static function decodeText(#[SensitiveParameter] string $text): string
    {
        if (preg_match('/%(?![0-9A-Fa-f]{2})/', $text, $broken, PREG_OFFSET_CAPTURE) === 1) {
            throw new PercentError(PercentKind::Escape, $broken[0][1]);
        }
        $decoded = self::decode($text);
        $valid = Utf8::validUpTo($decoded);
        if ($valid < \strlen($decoded)) {
            // Where in the text the byte at `valid` is written, so that a byte that starts no whole
            // character is named where the caller wrote it: each run of bytes before a `%` is itself
            // and each escape three bytes for one, walked a run at a time and keeping no place.
            $at = 0;
            $left = $valid;
            while (($plain = strcspn($text, '%', $at)) < $left) {
                $at += $plain + 3;
                $left -= $plain + 1;
            }
            throw new PercentError(PercentKind::Text, $at + $left);
        }

        return $decoded;
    }
}

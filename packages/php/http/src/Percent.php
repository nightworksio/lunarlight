<?php

declare(strict_types=1);

namespace Lunarlight\Http;

use SensitiveParameter;

/**
 * Percent-encoding, as RFC 3986 writes it (section 2.1), as the Rust crate's `percent` module
 * writes and reads it: one encoder and two decoders, so that every part of a URL is written and
 * read alike.
 *
 * {@see Percent::encode()} keeps the unreserved characters and the ones it is told to, and escapes
 * every other byte in upper-case hex. {@see Percent::decode()} is lenient, for a text a service
 * wrote, and reads a `%` that is no escape as itself; {@see Percent::decodeText()} is strict, for a
 * value that has to mean one thing, and refuses that `%` and bytes that are no UTF-8. Neither reads
 * `+` as a space: that is a form's rule, not a URL's.
 */
final class Percent
{
    /** The unreserved characters (RFC 3986, section 2.3), which mean the same escaped or not. */
    public const string UNRESERVED = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~';

    /**
     * `bytes` with every byte but the unreserved characters and the ASCII characters of `kept`
     * written as `%` and two upper-case hexadecimal digits. A `%` in `kept` is not kept, as it would
     * read as the start of an escape, and nor is a byte past ASCII, which is no character of a URL.
     */
    public static function encode(#[SensitiveParameter] string $bytes, string $kept = ''): string
    {
        $kept = self::UNRESERVED . preg_replace('/[^\x00-\x24\x26-\x7F]/', '', $kept);
        $encoded = '';
        $length = \strlen($bytes);
        for ($at = 0; $at < $length; $at += $run === 0 ? 1 : $run) {
            $run = strspn($bytes, $kept, $at);
            $encoded .= $run === 0 ? \sprintf('%%%02X', \ord($bytes[$at])) : substr($bytes, $at, $run);
        }

        return $encoded;
    }

    /**
     * The bytes `text` writes, each `%` and two hexadecimal digits, in either case, read as the byte
     * they name and anything else as itself: a `%` without two hexadecimal digits after it is a `%`.
     */
    public static function decode(#[SensitiveParameter] string $text): string
    {
        return (string) preg_replace_callback(
            '/%([0-9A-Fa-f]{2})/',
            static fn(array $escape): string => \chr((int) hexdec($escape[1])),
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
        if (preg_match('//u', $decoded) === 1) {
            return $decoded;
        }
        // The first byte of the decoded text that starts no whole character, and where in `text`
        // that byte is written.
        preg_match('/\A(?:[\x00-\x7F]|[\xC2-\xDF][\x80-\xBF]|\xE0[\xA0-\xBF][\x80-\xBF]'
            . '|[\xE1-\xEC\xEE\xEF][\x80-\xBF]{2}|\xED[\x80-\x9F][\x80-\xBF]|\xF0[\x90-\xBF][\x80-\xBF]{2}'
            . '|[\xF1-\xF3][\x80-\xBF]{3}|\xF4[\x80-\x8F][\x80-\xBF]{2})*/', $decoded, $whole);
        $valid = \strlen($whole[0] ?? '');
        $at = 0;
        for ($counted = 0; $counted < $valid; ++$counted) {
            $at += $text[$at] === '%' ? 3 : 1;
        }

        throw new PercentError(PercentKind::Text, $at);
    }
}

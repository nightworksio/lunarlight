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
     * `kept` is not kept, as it would read as the start of an escape, and nor is a byte past ASCII,
     * which is no character of a URL.
     */
    public static function encode(
        #[SensitiveParameter]
        string $bytes,
        #[SensitiveParameter]
        string $kept = '',
        string $base = self::UNRESERVED,
    ): string {
        $kept = $base . preg_replace('/[^\x00-\x24\x26-\x7F]/', '', $kept);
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
        return implode('+', array_map(
            static fn(string $part): string => self::encode($part, '', self::FORM),
            explode(' ', $bytes),
        ));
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
        // Each byte the text names, and where in the text it is written, so that a byte that starts
        // no whole character is named where the caller wrote it.
        $bytes = [];
        $places = [];
        $length = \strlen($text);
        for ($at = 0; $at < $length; $at += $text[$at] === '%' ? 3 : 1) {
            $bytes[] = $text[$at] === '%' ? (int) hexdec(substr($text, $at + 1, 2)) : \ord($text[$at]);
            $places[] = $at;
        }
        $invalid = self::firstInvalid($bytes);
        if ($invalid !== null) {
            throw new PercentError(PercentKind::Text, $places[$invalid]);
        }

        return self::decode($text);
    }

    /**
     * Which of `bytes` is the first that starts no whole character of UTF-8, as Rust finds it, or
     * null where each is part of one. It is read a byte at a time, so a long text costs no stack.
     *
     * @param list<int> $bytes
     */
    private static function firstInvalid(#[SensitiveParameter] array $bytes): ?int
    {
        $count = \count($bytes);
        for ($at = 0; $at < $count; $at += $length) {
            [$length, $low, $high] = self::shape($bytes[$at]);
            if ($length === 0) {
                return $at;
            }
            for ($next = 1; $next < $length; ++$next) {
                $byte = $bytes[$at + $next] ?? -1;
                if ($byte < $low || $byte > $high) {
                    return $at;
                }
                [$low, $high] = [0x80, 0xBF];
            }
        }

        return null;
    }

    /**
     * How long a character that starts with `lead` is, and the range its second byte is in.
     *
     * @return array{int, int, int}
     */
    private static function shape(int $lead): array
    {
        return match (true) {
            $lead < 0x80 => [1, 0x80, 0xBF],
            $lead >= 0xC2 && $lead <= 0xDF => [2, 0x80, 0xBF],
            $lead === 0xE0 => [3, 0xA0, 0xBF],
            $lead === 0xED => [3, 0x80, 0x9F],
            $lead >= 0xE1 && $lead <= 0xEF => [3, 0x80, 0xBF],
            $lead === 0xF0 => [4, 0x90, 0xBF],
            $lead === 0xF4 => [4, 0x80, 0x8F],
            $lead >= 0xF1 && $lead <= 0xF3 => [4, 0x80, 0xBF],
            default => [0, 0, 0],
        };
    }
}

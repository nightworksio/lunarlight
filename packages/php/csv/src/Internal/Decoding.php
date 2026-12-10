<?php

declare(strict_types=1);

namespace Lunarlight\Csv\Internal;

use Lunarlight\Bytes\Utf8;
use Lunarlight\Csv\CsvError;
use Lunarlight\Csv\Encoding;
use Lunarlight\Csv\Reason;
use SensitiveParameter;

/**
 * Bytes read as text, as the Rust crate reads them through `lunarlight-lines`: UTF-16 in the byte
 * order its mark says; UTF-8, its byte order mark left out; and, where the caller asks, bytes that
 * are not UTF-8 as Windows-1252, as WHATWG's encoding standard reads it. Nothing is replaced: a
 * byte that is not text is refused with its byte and the line the text read before it ends on.
 *
 * @internal
 */
final class Decoding
{
    /**
     * @var array<string, string> Each byte from `0x80` with its character, once
     *                            {@see Decoding::high()} has made them.
     */
    private static array $high = [];

    /** The byte order mark of UTF-8. */
    private const string UTF8_MARK = "\xEF\xBB\xBF";

    /**
     * What the bytes `0x80` to `0x9F` are in Windows-1252, where Latin-1 has control characters.
     * WHATWG's encoding standard leaves no byte undefined: the five Microsoft's table leaves out
     * keep the control character of their number, as every browser reads them.
     */
    private const array WINDOWS_1252 = [
        '€', "\u{81}", '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', "\u{8D}", 'Ž', "\u{8F}",
        "\u{90}", '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', "\u{9D}", 'ž', 'Ÿ',
    ];

    /**
     * The text of `bytes`, the encoding it was read in, and whether a byte order mark was left out.
     *
     * @return array{string, Encoding, bool}
     *
     * @throws CsvError for more bytes than `most`, or bytes that are not text
     */
    public static function read(#[SensitiveParameter] string $bytes, int $most, bool $windows1252): array
    {
        if (\strlen($bytes) > $most) {
            throw new CsvError(Reason::TooLarge, limit: $most);
        }
        if (str_starts_with($bytes, "\xFF\xFE")) {
            return [self::utf16($bytes, true), Encoding::Utf16Le, true];
        }
        if (str_starts_with($bytes, "\xFE\xFF")) {
            return [self::utf16($bytes, false), Encoding::Utf16Be, true];
        }
        $mark = str_starts_with($bytes, self::UTF8_MARK) ? 3 : 0;
        $body = substr($bytes, $mark);
        if (Utf8::is($body)) {
            return [$body, Encoding::Utf8, $mark > 0];
        }
        if ($windows1252) {
            return [self::windows1252($bytes), Encoding::Windows1252, false];
        }
        $read = Utf8::validUpTo($body);

        throw self::notText(substr($body, 0, $read), $mark + $read);
    }

    /**
     * `bytes` after their mark of two, read as UTF-16 with the low byte first where `low` says so.
     *
     * @throws CsvError for half of a surrogate pair without its other half, or a byte left over
     */
    private static function utf16(#[SensitiveParameter] string $bytes, bool $low): string
    {
        $size = \strlen($bytes);
        $unit = static fn(int $at): int => $low
            ? \ord($bytes[$at]) | \ord($bytes[$at + 1]) << 8
            : \ord($bytes[$at]) << 8 | \ord($bytes[$at + 1]);
        $text = '';
        for ($at = 2; $at + 1 < $size; $at += 2) {
            $first = $unit($at);
            $second = $at + 3 < $size ? $unit($at + 2) : 0;
            if ($first >= 0xD800 && $first < 0xDC00 && $second >= 0xDC00 && $second < 0xE000) {
                $text .= Utf8::chr(0x10000 + ($first - 0xD800 << 10) + ($second - 0xDC00));
                $at += 2;
            } elseif ($first >= 0xD800 && $first < 0xE000) {
                throw self::notText($text, $at);
            } else {
                $text .= Utf8::chr($first);
            }
        }
        if ($size % 2 === 1) {
            throw self::notText($text, $size - 1);
        }

        return $text;
    }

    /**
     * `bytes`, a character of Windows-1252 each, in one pass that writes the text and nothing
     * beside it: ASCII stays as it is, and each byte from `0x80` is the character of its own.
     */
    private static function windows1252(#[SensitiveParameter] string $bytes): string
    {
        return strtr($bytes, self::high());
    }

    /**
     * Each byte from `0x80` with the character it is in Windows-1252, made once.
     *
     * @return array<string, string>
     */
    private static function high(): array
    {
        if (self::$high === []) {
            for ($code = 0x80; $code <= 0xFF; ++$code) {
                self::$high[\chr($code)] = $code < 0xA0 ? self::WINDOWS_1252[$code - 0x80] : Utf8::chr($code);
            }
        }

        return self::$high;
    }

    /** The refusal of a byte that is not text, at `at`, after `before` was read. */
    private static function notText(#[SensitiveParameter] string $before, int $at): CsvError
    {
        return new CsvError(Reason::NotText, substr_count($before, "\n") + 1, $at);
    }
}

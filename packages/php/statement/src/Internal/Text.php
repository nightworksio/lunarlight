<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Bytes\Pcre;
use Lunarlight\Bytes\Text as Unicode;
use Lunarlight\Bytes\Utf8;
use RuntimeException;
use SensitiveParameter;

/**
 * Turning the bytes of a file into text, and tidying what a bank pads. What counts as white space
 * is what the Rust crate counts: Unicode's, which has U+0085 and not the byte order mark.
 *
 * @internal
 */
final class Text
{
    /** The byte order mark some exports open with. It is not part of the first field. */
    private const string BOM = "\u{FEFF}";

    /**
     * What the bytes `0x80` to `0x9F` are in Windows-1252, where Latin-1 has control characters.
     * The five that Windows-1252 leaves undefined keep the control character, as browsers read
     * them.
     */
    private const array WINDOWS_1252 = [
        "\u{20AC}", "\u{81}", "\u{201A}", "\u{192}", "\u{201E}", "\u{2026}", "\u{2020}", "\u{2021}",
        "\u{2C6}", "\u{2030}", "\u{160}", "\u{2039}", "\u{152}", "\u{8D}", "\u{17D}", "\u{8F}",
        "\u{90}", "\u{2018}", "\u{2019}", "\u{201C}", "\u{201D}", "\u{2022}", "\u{2013}", "\u{2014}",
        "\u{2DC}", "\u{2122}", "\u{161}", "\u{203A}", "\u{153}", "\u{9D}", "\u{17E}", "\u{178}",
    ];

    /** What a bank writes in a reference field that carries no reference. */
    private const array NO_REFERENCE = ['NOTPROVIDED', 'NONREF'];

    /**
     * The characters past ASCII that are ASCII in capitals, as Unicode makes them so. Every other
     * character past ASCII stays past it, so a reference holding one is no placeholder.
     */
    private const array CAPITALS_IN_ASCII = [
        "\u{DF}" => 'SS', "\u{131}" => 'I', "\u{17F}" => 'S', "\u{FB00}" => 'FF', "\u{FB01}" => 'FI',
        "\u{FB02}" => 'FL', "\u{FB03}" => 'FFI', "\u{FB04}" => 'FFL', "\u{FB05}" => 'ST', "\u{FB06}" => 'ST',
    ];

    /**
     * A capital sigma that ends a word, which is small `ς` where every other is `σ`: one after a
     * cased letter, and not before one, with what case ignores between them.
     */
    private const string FINAL_SIGMA = '/([^\P{Cased}\p{Case_Ignorable}]\p{Case_Ignorable}*)\x{3A3}'
        . '(?!\p{Case_Ignorable}*[^\P{Cased}\p{Case_Ignorable}])/u';

    /** @var ?array<string, string> each character past ASCII that has a small letter, and that letter */
    private static ?array $small = null;

    public static function trim(#[SensitiveParameter] string $text): string
    {
        return Unicode::trimmed($text);
    }

    public static function trimStart(#[SensitiveParameter] string $text): string
    {
        return Pcre::replaced('/^\p{White_Space}++/u', '', $text);
    }

    /**
     * The run at the end is tried only where a run starts: tried at every character, a long run
     * in the middle is read again from each of its characters by PCRE without its JIT.
     */
    public static function trimEnd(#[SensitiveParameter] string $text): string
    {
        return Pcre::replaced('/(?<!\p{White_Space})\p{White_Space}++$/uD', '', $text);
    }

    /**
     * `text` with every run of white space made one space, and none at either end. A narrative
     * arrives padded to a column width and broken over lines.
     */
    public static function collapse(#[SensitiveParameter] string $text): string
    {
        return implode(' ', Unicode::words($text));
    }

    /**
     * `text` without the white space around it, or nothing when nothing is left. A field a bank
     * left blank states nothing, which is not the empty string.
     */
    public static function stated(#[SensitiveParameter] string $text): ?string
    {
        $trimmed = self::trim($text);

        return $trimmed === '' ? null : $trimmed;
    }

    /** `text` without the byte order mark it may open with. */
    public static function withoutBom(#[SensitiveParameter] string $text): string
    {
        return str_starts_with($text, self::BOM) ? substr($text, 3) : $text;
    }

    /**
     * The text of a line-based export. A file that is valid UTF-8 is UTF-8. One that is not was
     * written by a bank still on Windows-1252, and is read as that: every byte has a character
     * there, so the name of a counterparty stays a name, and every language decodes it to the
     * same text.
     */
    public static function decode(#[SensitiveParameter] string $bytes): string
    {
        if (Utf8::is($bytes)) {
            return self::withoutBom($bytes);
        }
        $decoded = '';
        foreach (str_split($bytes) as $byte) {
            $code = \ord($byte);
            $decoded .= match (true) {
                $code < 0x80 => $byte,
                $code < 0xA0 => self::WINDOWS_1252[$code - 0x80],
                default => \chr(0xC0 | $code >> 6) . \chr(0x80 | $code & 0x3F),
            };
        }

        return $decoded;
    }

    /**
     * The lines of `text` as Rust's `str::lines` gives them: each ends at `\n`, which a `\r`
     * before it ends with, and a last line that is empty is none.
     *
     * @return list<string>
     */
    public static function lines(#[SensitiveParameter] string $text): array
    {
        $parts = explode("\n", $text);
        $ended = \count($parts) - 1;
        if ($parts[$ended] === '') {
            array_pop($parts);
        }
        foreach ($parts as $at => $line) {
            if ($at < $ended && str_ends_with($line, "\r")) {
                $parts[$at] = substr($line, 0, -1);
            }
        }

        return $parts;
    }

    /**
     * The characters of `text`, which is UTF-8.
     *
     * @return list<string>
     */
    public static function characters(#[SensitiveParameter] string $text): array
    {
        $characters = preg_split('//u', $text, -1, PREG_SPLIT_NO_EMPTY);

        return $characters === false ? [] : $characters;
    }

    /** The character of code point `point`, in UTF-8; a surrogate, which none is, as its three bytes. */
    public static function chr(int $point): string
    {
        return match (true) {
            $point < 0x80 => \chr($point),
            $point < 0x800 => \chr(0xC0 | $point >> 6) . \chr(0x80 | $point & 0x3F),
            $point < 0x10000 => \chr(0xE0 | $point >> 12) . \chr(0x80 | $point >> 6 & 0x3F)
                . \chr(0x80 | $point & 0x3F),
            default => \chr(0xF0 | $point >> 18) . \chr(0x80 | $point >> 12 & 0x3F) . \chr(0x80 | $point >> 6 & 0x3F)
                . \chr(0x80 | $point & 0x3F),
        };
    }

    /** How many bytes the character of UTF-8 that starts with `lead` is. */
    public static function width(#[SensitiveParameter] string $lead): int
    {
        $byte = \ord($lead);

        return $byte < 0x80 ? 1 : ($byte < 0xE0 ? 2 : ($byte < 0xF0 ? 3 : 4));
    }

    /**
     * `text` cut after its first `count` bytes, or nothing where it is shorter or a character
     * spans the cut, as Rust's `split_at_checked` cuts.
     *
     * @return ?array{string, string}
     */
    public static function splitAtBytes(#[SensitiveParameter] string $text, int $count): ?array
    {
        $boundary = $count === \strlen($text) || (\ord($text[$count] ?? "\x80") & 0xC0) !== 0x80;

        return $count <= \strlen($text) && $boundary ? [substr($text, 0, $count), substr($text, $count)] : null;
    }

    /** The line `offset` bytes into `text` is on, counted from one: a line ends at `\n`. */
    public static function lineOf(#[SensitiveParameter] string $text, int $offset): int
    {
        return substr_count($text, "\n", 0, max(0, min($offset, \strlen($text)))) + 1;
    }

    /** `candidate` when it is a reference, and nothing when it is blank or a placeholder for none. */
    public static function reference(#[SensitiveParameter] ?string $candidate): ?string
    {
        $given = $candidate === null ? null : self::stated($candidate);

        return $given === null
            || \in_array(strtoupper(strtr($given, self::CAPITALS_IN_ASCII)), self::NO_REFERENCE, true)
            ? null
            : $given;
    }

    /** Whether every character of `text` is an ASCII digit, which the empty text is. */
    public static function digits(#[SensitiveParameter] string $text): bool
    {
        return strspn($text, '0123456789') === \strlen($text);
    }

    /**
     * `text` with its letters small, as Unicode makes them so and Rust's `to_lowercase` does,
     * from `data/lower.txt`.
     */
    public static function lower(#[SensitiveParameter] string $text): string
    {
        $ascii = strtolower($text);
        if (preg_match('/[\x80-\xFF]/', $ascii) !== 1) {
            return $ascii;
        }
        self::$small ??= self::small();

        return strtr(Pcre::replaced(self::FINAL_SIGMA, "\$1\u{3C2}", $ascii), self::$small);
    }

    /**
     * What `data/lower.txt` says: each character past ASCII that has a small letter, and that
     * letter.
     *
     * @return array<string, string>
     */
    private static function small(): array
    {
        $small = [];
        $point = static fn(#[SensitiveParameter] string $hex): int => (int) hexdec($hex);
        $text = @file_get_contents(\dirname(__DIR__, 2) . '/data/lower.txt');
        $text = \is_string($text) ? $text : throw new RuntimeException('data/lower.txt cannot be read');
        foreach (explode("\n", rtrim($text, "\n")) as $line) {
            $fields = explode(';', $line);
            if ($fields[0] === 'm') {
                $small[self::chr($point($fields[1]))] = implode(
                    '',
                    Lists::map(static fn(
                        #[SensitiveParameter]
                        string $one,
                    ): string => self::chr($point($one)), explode(' ', $fields[2])),
                );
            } elseif ($fields[0] === 'r') {
                for ($at = $point($fields[1]); $at <= $point($fields[2]); $at += (int) $fields[3]) {
                    $small[self::chr($at)] = self::chr($at + (int) $fields[4]);
                }
            }
        }

        return $small;
    }
}

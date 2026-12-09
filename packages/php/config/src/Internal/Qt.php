<?php

declare(strict_types=1);

namespace Lunarlight\Config\Internal;

use Lunarlight\Config\IniValue;
use SensitiveParameter;

/**
 * Keys and values as `QSettings` writes and reads them in an INI file, as the Rust crate's
 * `ini::qt` does after Qt 6's `qsettings.cpp`: `iniUnescapedKey`, `iniEscapedKey`,
 * `iniUnescapedStringList` with `stringToVariant`, and `variantToString` with `iniEscapedString`
 * and `iniEscapedStringList`. A value is worked on as UTF-16 units, as Qt works on it.
 *
 * @internal
 */
final class Qt
{
    /** The key or the section name `written`, as Qt reads it. */
    public static function unescapedKey(#[SensitiveParameter] string $written): string
    {
        $units = self::units($written);
        $out = [];
        $count = \count($units);
        for ($at = 0; $at < $count;) {
            $unit = $units[$at++];
            if ($unit === 0x5C) {
                $out[] = 0x2F;
                continue;
            }
            if ($unit !== 0x25 || $at === $count) {
                $out[] = $unit;
                continue;
            }
            $wide = ($units[$at] ?? 0) === 0x55;
            $first = $wide ? $at + 1 : $at;
            $digits = self::string(\array_slice($units, $first, $wide ? 4 : 2));
            if (\strlen($digits) === ($wide ? 4 : 2) && ctype_xdigit($digits)) {
                $out[] = (int) hexdec($digits);
                $at = $first + \strlen($digits);
            } else {
                $out[] = 0x25;
            }
        }

        return self::string($out);
    }

    /** The key or the section name `key`, as Qt writes it. */
    public static function escapedKey(#[SensitiveParameter] string $key): string
    {
        $out = '';
        foreach (self::units($key) as $unit) {
            $out .= match (true) {
                $unit === 0x2F => '\\',
                $unit < 0x80 && preg_match('/^[A-Za-z0-9_.\-]$/', \chr($unit)) === 1 => \chr($unit),
                $unit <= 0xFF => \sprintf('%%%02X', $unit),
                default => \sprintf('%%U%04X', $unit),
            };
        }

        return $out;
    }

    /** The value the bytes after a key's `=` say, as Qt reads it. */
    public static function unescaped(#[SensitiveParameter] string $raw): IniValue
    {
        [$items, $list] = self::items(self::units($raw));
        $values = array_map(static fn(array $item): IniValue => self::typed(self::string($item)), $items);

        return $list ? IniValue::list($values) : ($values[0] ?? IniValue::text(''));
    }

    /**
     * The items of a value as UTF-16 units, as `iniUnescapedStringList` reads them, and whether a
     * `,` outside quotes makes them a list.
     *
     * @param list<int> $units
     *
     * @return array{list<list<int>>, bool}
     */
    private static function items(#[SensitiveParameter] array $units): array
    {
        $items = [];
        $item = [];
        $list = false;
        $quoted = false;
        $inQuotes = false;
        $at = self::skipSpaces($units, 0);
        $keep = 0;
        $count = \count($units);
        while ($at < $count) {
            $unit = $units[$at++];
            if ($unit === 0x5C) {
                if ($at >= $count) {
                    // A `\` that ends the value ends it with no spaces chopped.
                    $keep = \count($item);
                    break;
                }
                [$pushed, $at] = self::escape($units, $at + 1, $units[$at]);
                if ($pushed !== null) {
                    $item[] = $pushed;
                }
                $keep = \count($item);
            } elseif ($unit === 0x22) {
                $quoted = true;
                $inQuotes = !$inQuotes;
                if (!$inQuotes) {
                    $at = self::skipSpaces($units, $at);
                }
            } elseif ($unit === 0x2C && !$inQuotes) {
                if (!$quoted) {
                    self::chop($item, $keep);
                }
                $list = true;
                $items[] = $item;
                [$item, $quoted, $keep] = [[], false, 0];
                $at = self::skipSpaces($units, $at);
            } else {
                $item[] = $unit;
            }
        }
        if (!$quoted) {
            self::chop($item, $keep);
        }
        $items[] = $item;

        return [$items, $list];
    }

    /**
     * What the escape `\` and `next` gives, with the unit after it at `at`, and where the text goes on.
     *
     * @param list<int> $units
     *
     * @return array{?int, int}
     */
    private static function escape(#[SensitiveParameter] array $units, int $at, int $next): array
    {
        $named = [0x61 => 0x07, 0x62 => 0x08, 0x66 => 0x0C, 0x6E => 0x0A, 0x72 => 0x0D, 0x74 => 0x09, 0x76 => 0x0B];
        if (isset($named[$next])) {
            return [$named[$next], $at];
        }
        if (\in_array($next, [0x22, 0x3F, 0x27, 0x5C], true)) {
            return [$next, $at];
        }
        if ($next === 0x0A || $next === 0x0D) {
            // A line end escaped goes on to the next line; `\r\n` and `\n\r` are one line end.
            $other = $units[$at] ?? 0;
            $paired = ($other === 0x0A || $other === 0x0D) && $other !== $next;

            return [null, $paired ? $at + 1 : $at];
        }
        $octal = $next >= 0x30 && $next <= 0x37;
        if ($next !== 0x78 && !$octal) {
            // Any other character after a `\` is dropped with it.
            return [null, $at];
        }
        $radix = $octal ? 8 : 16;
        $value = $octal ? $next - 0x30 : 0;
        $digits = $octal ? 1 : 0;
        while (isset($units[$at]) && $units[$at] < 0x80 && ($digit = self::digit(\chr($units[$at]), $radix)) !== null) {
            $value = ($value * $radix + $digit) & 0xFFFF;
            ++$at;
            ++$digits;
        }

        // `\x` with no digit after it gives nothing.
        return [$digits > 0 ? $value : null, $at];
    }

    /** The value of the digit `character` in `radix`, or null where it is none. */
    private static function digit(#[SensitiveParameter] string $character, int $radix): ?int
    {
        $value = strpos('0123456789abcdef', strtolower($character));

        return $value !== false && $value < $radix ? $value : null;
    }

    /** @param list<int> $units */
    private static function skipSpaces(#[SensitiveParameter] array $units, int $at): int
    {
        while (($units[$at] ?? 0) === 0x20 || ($units[$at] ?? 0) === 0x09) {
            ++$at;
        }

        return $at;
    }

    /** @param list<int> $item */
    private static function chop(#[SensitiveParameter] array &$item, int $keep): void
    {
        while (\count($item) > $keep && \in_array($item[\count($item) - 1], [0x20, 0x09], true)) {
            array_pop($item);
        }
    }

    /** The value the item `text` is, as `stringToVariant` reads it. */
    private static function typed(#[SensitiveParameter] string $text): IniValue
    {
        if (str_starts_with($text, '@') && str_ends_with($text, ')')) {
            $inside = static fn(string $prefix): ?string => str_starts_with($text, $prefix)
                ? substr($text, \strlen($prefix), -1)
                : null;
            $bytes = $inside('@ByteArray(');
            if ($bytes !== null) {
                return IniValue::bytes(implode('', array_map(
                    static fn(int $unit): string => $unit <= 0xFF ? \chr($unit) : '?',
                    self::units($bytes),
                )));
            }
            $said = $inside('@String(');
            if ($said !== null) {
                return IniValue::text($said);
            }
            if (str_starts_with($text, '@Variant(') || str_starts_with($text, '@DateTime(')) {
                return IniValue::kept($text);
            }
            foreach (['@Rect(' => 4, '@Size(' => 2, '@Point(' => 2] as $prefix => $count) {
                if (str_starts_with($text, $prefix)) {
                    $numbers = self::arguments($text, \strlen($prefix));
                    if (\count($numbers) === $count) {
                        return match ($prefix) {
                            '@Rect(' => IniValue::rect(...$numbers),
                            '@Size(' => IniValue::size(...$numbers),
                            default => IniValue::point(...$numbers),
                        };
                    }
                }
            }
            if ($text === '@Invalid()') {
                return IniValue::invalid();
            }
        }

        return IniValue::text(str_starts_with($text, '@@') ? substr($text, 1) : $text);
    }

    /**
     * The numbers after the `(` that ends at byte `at` of `text`, as `splitArgs` parts them and
     * `toInt` reads each: an item ends at a space and at each `)`, and one that is no number is 0.
     *
     * @return list<int>
     */
    private static function arguments(#[SensitiveParameter] string $text, int $at): array
    {
        $numbers = [];
        $item = '';
        foreach (mb_str_split(substr($text, $at), 1, 'UTF-8') as $character) {
            if ($character === ')') {
                $numbers[] = self::number($item);
            } elseif ($character === ' ') {
                $numbers[] = self::number($item);
                $item = '';
            } else {
                $item .= $character;
            }
        }

        return $numbers;
    }

    /**
     * The number `item` says, as `QString::toInt` reads it: an optional sign and decimal digits that
     * 32 bits hold, leading zeros among them, Unicode's white space at its edges left out, as
     * `QChar::isSpace` takes it; 0 for anything else.
     */
    private static function number(#[SensitiveParameter] string $item): int
    {
        // The zeros in front are taken off after the digits are read: `0*` before `[0-9]+` would
        // try every way of parting a run of zeros between the two before giving up on what follows.
        if (preg_match('/^([+-]?)([0-9]+)$/D', Lines::trimmed($item), $parts) !== 1) {
            return 0;
        }
        $digits = ltrim($parts[2], '0');
        if (\strlen($digits) > 10) {
            return 0;
        }
        $number = (int) $digits * ($parts[1] === '-' ? -1 : 1);

        return $number >= -2_147_483_648 && $number <= 2_147_483_647 ? $number : 0;
    }

    /** `value` as Qt writes it after a key's `=`; null for a list within a list. */
    public static function escaped(IniValue $value): ?string
    {
        if ($value->kind !== 'list') {
            return self::escapedString(self::spelled($value));
        }
        $items = $value->items();
        if ($items === []) {
            return '@Invalid()';
        }
        $written = [];
        foreach ($items as $item) {
            if ($item->kind === 'list') {
                return null;
            }
            $written[] = self::escapedString(self::spelled($item));
        }

        return implode(', ', $written);
    }

    /** The text Qt makes of a value that is no list, as `variantToString` makes it. */
    private static function spelled(IniValue $value): string
    {
        $said = $value->said() ?? '';
        $numbers = implode(' ', $value->numbers());

        return match ($value->kind) {
            'text' => match (true) {
                str_contains($said, "\0") => "@String({$said})",
                str_starts_with($said, '@') => "@{$said}",
                default => $said,
            },
            'kept' => $said,
            'bytes' => '@ByteArray(' . mb_convert_encoding($said, 'UTF-8', 'ISO-8859-1') . ')',
            'rect' => "@Rect({$numbers})",
            'size' => "@Size({$numbers})",
            'point' => "@Point({$numbers})",
            default => '@Invalid()',
        };
    }

    /** `text` as `iniEscapedString` writes it. */
    private static function escapedString(#[SensitiveParameter] string $text): string
    {
        // A byte array and a binary stream, a date's among them, are written a character a byte, each
        // past ASCII as its code; anything else as UTF-8.
        $codec = !(str_starts_with($text, '@ByteArray(') || str_starts_with($text, '@Variant(')
            || str_starts_with($text, '@DateTime('));
        $named = [
            "\x07" => '\\a', "\x08" => '\\b', "\x0C" => '\\f', "\n" => '\\n',
            "\r" => '\\r', "\t" => '\\t', "\x0B" => '\\v', '"' => '\\"', '\\' => '\\\\',
        ];
        $out = '';
        $digitEscaped = false;
        foreach (mb_str_split($text, 1, 'UTF-8') as $character) {
            $code = mb_ord($character, 'UTF-8');
            if ($digitEscaped && ctype_xdigit($character)) {
                $out .= '\\x' . dechex($code);
                continue;
            }
            $digitEscaped = false;
            if ($character === "\0") {
                $out .= '\\0';
                $digitEscaped = true;
            } elseif (isset($named[$character])) {
                $out .= $named[$character];
            } elseif ($code <= 0x1F || ($code >= 0x7F && !$codec)) {
                foreach (self::units($character) as $unit) {
                    $out .= '\\x' . dechex($unit);
                }
                $digitEscaped = true;
            } else {
                $out .= $character;
            }
        }
        $quotes = strpbrk($text, ';,=') !== false || str_starts_with($out, ' ') || str_ends_with($out, ' ');

        return $quotes ? "\"{$out}\"" : $out;
    }

    /**
     * The UTF-16 units of `text`.
     *
     * @return list<int>
     */
    private static function units(#[SensitiveParameter] string $text): array
    {
        $units = [];
        foreach (mb_str_split($text, 1, 'UTF-8') as $character) {
            $code = mb_ord($character, 'UTF-8');
            if ($code > 0xFFFF) {
                $code -= 0x10000;
                $units[] = 0xD800 | ($code >> 10);
                $units[] = 0xDC00 | ($code & 0x3FF);
            } else {
                $units[] = $code;
            }
        }

        return $units;
    }

    /**
     * The text `units` are, an unpaired surrogate read as U+FFFD.
     *
     * @param list<int> $units
     */
    private static function string(#[SensitiveParameter] array $units): string
    {
        $out = '';
        $count = \count($units);
        for ($at = 0; $at < $count; ++$at) {
            $unit = $units[$at];
            $low = $units[$at + 1] ?? 0;
            if ($unit >= 0xD800 && $unit <= 0xDBFF && $low >= 0xDC00 && $low <= 0xDFFF) {
                $out .= mb_chr(0x10000 + (($unit - 0xD800) << 10) + ($low - 0xDC00), 'UTF-8');
                ++$at;
            } else {
                $out .= mb_chr($unit >= 0xD800 && $unit <= 0xDFFF ? 0xFFFD : $unit, 'UTF-8');
            }
        }

        return $out;
    }
}

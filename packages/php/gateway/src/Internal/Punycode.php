<?php

declare(strict_types=1);

namespace Lunarlight\Gateway\Internal;

use SensitiveParameter;

/**
 * Punycode (RFC 3492), which writes a label of a host name in another script in IDNA's ASCII form,
 * read back to the label's code points.
 *
 * @internal
 */
final class Punycode
{
    private const int BASE = 36;
    private const int T_MIN = 1;
    private const int T_MAX = 26;
    private const int SKEW = 38;
    private const int DAMP = 700;

    /**
     * The code points the Punycode `text` (RFC 3492) decodes to, or nothing where it decodes to
     * none.
     *
     * @return ?list<int>
     */
    public static function decode(#[SensitiveParameter] string $text): ?array
    {
        $at = strrpos($text, '-');
        $basic = $at === false ? '' : substr($text, 0, $at);
        $output = $basic === '' ? [] : array_map(\ord(...), str_split($basic));
        if (array_any($output, static fn(int $code): bool => $code > 0x7F)) {
            return null;
        }
        $n = 0x80;
        $i = 0;
        $bias = 72;
        $index = $at === false ? 0 : $at + 1;
        $length = \strlen($text);
        while ($index < $length) {
            $old = $i;
            $weight = 1;
            for ($k = self::BASE; ; $k += self::BASE) {
                $digit = self::digitOf(\ord($text[$index] ?? "\0"));
                ++$index;
                if ($digit === null) {
                    return null;
                }
                $i += $digit * $weight;
                $t = $k <= $bias ? self::T_MIN : ($k >= $bias + self::T_MAX ? self::T_MAX : $k - $bias);
                if ($digit < $t) {
                    break;
                }
                $weight *= self::BASE - $t;
                if ($i > 0x7FFF_FFFF || $weight > 0x7FFF_FFFF) {
                    return null;
                }
            }
            $count = \count($output) + 1;
            $bias = self::adapt($i - $old, $count, $old === 0);
            $n += intdiv($i, $count);
            $i %= $count;
            if ($n > 0x10_FFFF || ($n >= 0xD800 && $n < 0xE000)) {
                return null;
            }
            array_splice($output, $i, 0, [$n]);
            ++$i;
        }

        return $output;
    }

    /** The value of a Punycode digit, or nothing where it is none. */
    private static function digitOf(int $code): ?int
    {
        return match (true) {
            $code >= 0x61 && $code <= 0x7A => $code - 0x61,
            $code >= 0x30 && $code <= 0x39 => $code - 0x30 + 26,
            default => null,
        };
    }

    private static function adapt(int $delta, int $length, bool $first): int
    {
        $scaled = $first ? intdiv($delta, self::DAMP) : $delta >> 1;
        $scaled += intdiv($scaled, $length);
        $k = 0;
        while ($scaled > ((self::BASE - self::T_MIN) * self::T_MAX) >> 1) {
            $scaled = intdiv($scaled, self::BASE - self::T_MIN);
            $k += self::BASE;
        }

        return $k + intdiv((self::BASE - self::T_MIN + 1) * $scaled, $scaled + self::SKEW);
    }
}

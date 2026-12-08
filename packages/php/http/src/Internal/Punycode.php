<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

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
    private const int INITIAL_BIAS = 72;
    private const int INITIAL_N = 0x80;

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
        $n = self::INITIAL_N;
        $i = 0;
        $bias = self::INITIAL_BIAS;
        $index = $at === false ? 0 : $at + 1;
        $length = \strlen($text);
        while ($index < $length) {
            $old = $i;
            $weight = 1;
            $count = \count($output) + 1;
            // The first `i` at which the code point passes the last there is. The number only
            // grows, so it is refused there, before it grows past what an integer holds.
            $past = (0x11_0000 - $n) * $count;
            for ($k = self::BASE; ; $k += self::BASE) {
                $digit = self::digitOf(\ord($text[$index] ?? "\0"));
                ++$index;
                if ($digit === null) {
                    return null;
                }
                $i += $digit * $weight;
                if ($i >= $past) {
                    return null;
                }
                $t = max(self::T_MIN, min(self::T_MAX, $k - $bias));
                if ($digit < $t) {
                    break;
                }
                $weight *= self::BASE - $t;
            }
            $bias = self::adapt($i - $old, $count, $old === 0);
            $n += intdiv($i, $count);
            $i %= $count;
            if ($n >= 0xD800 && $n < 0xE000) {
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

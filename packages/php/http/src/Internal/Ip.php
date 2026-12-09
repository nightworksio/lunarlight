<?php

declare(strict_types=1);

namespace Lunarlight\Http\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * The IPv4 and IPv6 addresses a URL's host may be, read and written as the WHATWG URL parser
 * reads and writes them.
 *
 * @internal
 */
final class Ip
{
    /**
     * The IPv4 address `host` writes, in any of the forms the parser reads: up to four numbers,
     * each decimal, octal after a `0` or hexadecimal after a `0x`, the last filling the bytes the
     * others leave; null where it is none.
     */
    public static function v4(#[SensitiveParameter] string $host): ?int
    {
        // One empty part after the last is taken off, as the parser takes it off.
        $parts = explode('.', str_ends_with($host, '.') ? substr($host, 0, -1) : $host);
        if (\count($parts) > 4) {
            return null;
        }
        $numbers = [];
        foreach ($parts as $part) {
            $number = $part === '' ? null : self::number($part);
            if ($number === null) {
                return null;
            }
            $numbers[] = $number;
        }
        $last = array_pop($numbers);
        foreach ($numbers as $number) {
            if ($number > 255) {
                return null;
            }
        }
        if ($last >= 256 ** (4 - \count($numbers))) {
            return null;
        }
        $address = $last;
        foreach ($numbers as $index => $number) {
            $address += $number << (8 * (3 - $index));
        }

        return $address;
    }

    /**
     * The number `part` of an IPv4 address writes, where it is one: held to what passes every
     * address, so a longer one is no address either.
     */
    public static function number(#[SensitiveParameter] string $part): ?int
    {
        [$digits, $base, $pattern] = match (true) {
            str_starts_with($part, '0x') || str_starts_with($part, '0X') => [substr($part, 2), 16, '/^[0-9a-fA-F]*$/D'],
            // A zero of its own is the same number read either way.
            str_starts_with($part, '0') => [$part, 8, '/^[0-7]*$/D'],
            default => [$part, 10, '/^[0-9]*$/D'],
        };
        if (preg_match($pattern, $digits) !== 1) {
            return null;
        }
        $digits = ltrim($digits, '0');
        // Past 2^32 no number is an address, and a long one is held there, as it is refused alike.
        if (\strlen($digits) > 12) {
            return 1 << 32;
        }

        return $digits === '' ? 0 : (int) base_convert($digits, $base, 10);
    }

    /**
     * The eight groups of the IPv6 address `text` writes, with `::` for a run of zeros and the
     * last two groups as an IPv4 address where it writes them so; null where it is none.
     *
     * @return ?list<int>
     */
    public static function v6(#[SensitiveParameter] string $text): ?array
    {
        $halves = explode('::', $text);
        if (\count($halves) > 2) {
            return null;
        }
        $front = self::groups($halves[0], \count($halves) === 1);
        $back = \count($halves) === 2 ? self::groups($halves[1], true) : [];
        if ($front === null || $back === null) {
            return null;
        }
        $missing = 8 - \count($front) - \count($back);
        if (\count($halves) === 2 ? $missing < 1 : $missing !== 0) {
            return null;
        }

        return [...array_pad($front, 8 - \count($back), 0), ...$back];
    }

    /**
     * The IPv6 address `groups`, as the parser writes it: each group in lower-case hexadecimal
     * without leading zeros, the first longest run of two or more zero groups as `::`.
     *
     * @param list<int> $groups
     */
    public static function v6Written(#[SensitiveParameter] array $groups): string
    {
        // The run of zeros that ends at each group, kept where it is longer than every run before.
        [$start, $length, $run] = [null, 1, 0];
        foreach ($groups as $at => $group) {
            $run = $group === 0 ? $run + 1 : 0;
            if ($run > $length) {
                [$start, $length] = [$at + 1 - $run, $run];
            }
        }
        $hex = Lists::map(dechex(...), $groups);
        if ($start === null) {
            return implode(':', $hex);
        }

        return implode(':', \array_slice($hex, 0, $start)) . '::' . implode(':', \array_slice($hex, $start + $length));
    }

    /**
     * The groups of one side of a `::`, each one to four hexadecimal digits, and where `last`, an
     * IPv4 address in four decimal numbers as its last two.
     *
     * @return ?list<int>
     */
    private static function groups(#[SensitiveParameter] string $text, bool $last): ?array
    {
        if ($text === '') {
            return [];
        }
        $pieces = explode(':', $text);
        $groups = [];
        foreach ($pieces as $index => $piece) {
            if ($last && $index === \count($pieces) - 1 && str_contains($piece, '.')) {
                $four = self::dotted($piece);
                if ($four === null) {
                    return null;
                }
                $groups[] = $four >> 16;
                $groups[] = $four & 0xFFFF;
            } elseif (\strlen($piece) <= 4 && ctype_xdigit($piece)) {
                $groups[] = intval($piece, 16);
            } else {
                return null;
            }
        }

        return $groups;
    }

    /** An IPv4 address within an IPv6 one: four decimal numbers to 255, none with a leading zero. */
    private static function dotted(#[SensitiveParameter] string $text): ?int
    {
        if (preg_match('/\A(?:(?:0|[1-9][0-9]{0,2})\.){3}(?:0|[1-9][0-9]{0,2})\z/', $text) !== 1) {
            return null;
        }
        // The pattern refuses a leading zero, which some systems' ip2long reads, and ip2long refuses
        // a number past 255.
        $address = ip2long($text);

        return $address === false ? null : $address;
    }
}

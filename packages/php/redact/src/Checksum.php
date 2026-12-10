<?php

declare(strict_types=1);

namespace Lunarlight\Redact;

use SensitiveParameter;

/**
 * A sum the characters of a value hold to, asked of what a {@see Shape}'s pattern finds before it is
 * removed.
 *
 * A pattern finds a number of the right length; a checksum tells a number that is one from a number
 * that only looks like one. Most of what a log or a letter writes in nine digits is an amount, a count
 * or an order, and about one in eleven of those passes the 11-test; most of what starts with a country's
 * letters and two digits is a code, and one in 97 passes mod 97.
 */
enum Checksum: string
{
    /**
     * An IBAN, by ISO 13616: the length its country's code gives it, its check digits two digits, and
     * what is left over modulo 97 one, with the first four characters moved to the end and each letter
     * read as two digits (`A` is 10, `Z` 35). It is read in capitals, as ISO 13616 writes one,
     * electronically or in groups of four with a space between them, and what follows it is a space or
     * nothing: a run that goes on past its length is a longer code that only starts like an IBAN.
     */
    case Iban = 'iban';

    /**
     * A Dutch citizen service number (BSN), by the 11-test: nine digits, not all of them zero, the
     * first eight weighed from 9 down to 2 and the last by -1, whose sum divides by eleven.
     */
    case Bsn = 'bsn';

    /**
     * The length of an IBAN in each country that has one, by the country's code of ISO 3166-1: SWIFT's
     * IBAN Registry, release 101. SWIFT keeps the registry for ISO 13616, and a code it does not list
     * has no IBAN. They are the Rust crate's, and a test holds them to it.
     *
     * @internal
     */
    public const array IBAN_LENGTHS = [
        'AD' => 24, 'AE' => 23, 'AL' => 28, 'AT' => 20, 'AZ' => 28, 'BA' => 20, 'BE' => 16, 'BG' => 22,
        'BH' => 22, 'BI' => 27, 'BR' => 29, 'BY' => 28, 'CH' => 21, 'CR' => 22, 'CY' => 28, 'CZ' => 24,
        'DE' => 22, 'DJ' => 27, 'DK' => 18, 'DO' => 28, 'EE' => 20, 'EG' => 29, 'ES' => 24, 'FI' => 18,
        'FK' => 18, 'FO' => 18, 'FR' => 27, 'GB' => 22, 'GE' => 22, 'GI' => 23, 'GL' => 18, 'GR' => 27,
        'GT' => 28, 'HN' => 28, 'HR' => 21, 'HU' => 28, 'IE' => 22, 'IL' => 23, 'IQ' => 23, 'IS' => 26,
        'IT' => 27, 'JO' => 30, 'KW' => 30, 'KZ' => 20, 'LB' => 28, 'LC' => 32, 'LI' => 21, 'LT' => 20,
        'LU' => 20, 'LV' => 21, 'LY' => 25, 'MC' => 27, 'MD' => 24, 'ME' => 22, 'MK' => 19, 'MN' => 20,
        'MR' => 27, 'MT' => 31, 'MU' => 30, 'NI' => 28, 'NL' => 18, 'NO' => 15, 'OM' => 23, 'PK' => 24,
        'PL' => 28, 'PS' => 29, 'PT' => 25, 'QA' => 29, 'RO' => 24, 'RS' => 22, 'RU' => 33, 'SA' => 24,
        'SC' => 31, 'SD' => 18, 'SE' => 24, 'SI' => 19, 'SK' => 24, 'SM' => 27, 'SO' => 23, 'ST' => 25,
        'SV' => 28, 'TL' => 23, 'TN' => 24, 'TR' => 26, 'UA' => 29, 'VA' => 22, 'VG' => 24, 'XK' => 20,
        'YE' => 30,
    ];

    /**
     * The weights of the 11-test, from the first digit of a BSN to its last. The last digit's weight is
     * -1, written as 10, which is the same modulo 11.
     */
    private const array BSN_WEIGHTS = [9, 8, 7, 6, 5, 4, 3, 2, 10];

    /**
     * How many bytes of `found`, from its start, are a value whose sum holds, or nothing where none is.
     *
     * The value may be shorter than what was found. An IBAN written in groups of four is found with
     * what follows in more groups, as a pattern does not know how long the country's IBAN is:
     * `BE68 5390 0754 7034 2026` is a Belgian IBAN and a year.
     *
     * @internal
     */
    public function kept(#[SensitiveParameter] string $found): ?int
    {
        return match ($this) {
            self::Iban => self::iban($found),
            self::Bsn => self::bsn($found),
        };
    }

    /** How long the IBAN at the start of `found` is, written with its spaces, if one is there. */
    private static function iban(#[SensitiveParameter] string $found): ?int
    {
        $length = self::IBAN_LENGTHS[substr($found, 0, 2)] ?? null;
        if ($length === null) {
            return null;
        }
        $value = '';
        $end = 0;
        $spaced = false;
        for ($at = 0; $at < \strlen($found) && \strlen($value) < $length; ++$at) {
            $byte = $found[$at];
            if ($byte === ' ' && !$spaced && \strlen($value) % 4 === 0) {
                // A space stands between groups of four, and one at a time. The country's letters are
                // before the first.
                $spaced = true;
            } elseif (($byte >= 'A' && $byte <= 'Z') || ($byte >= '0' && $byte <= '9')) {
                $value .= $byte;
                $spaced = false;
            } else {
                return null;
            }
            $end = $at + 1;
        }
        $ends = $end === \strlen($found) || $found[$end] === ' ';
        $digits = strspn($value, '0123456789', 2, 2) === 2;

        return \strlen($value) === $length && $ends && $digits && self::mod97($value) === 1 ? $end : null;
    }

    /**
     * What is left of `value` modulo 97, with its first four characters moved to its end and each
     * letter read as the two digits of its place after the digits: `A` is 10.
     */
    private static function mod97(#[SensitiveParameter] string $value): int
    {
        $left = 0;
        foreach (str_split(substr($value, 4) . substr($value, 0, 4)) as $character) {
            $digit = (int) base_convert($character, 36, 10);
            $left = ($left * ($digit < 10 ? 10 : 100) + $digit) % 97;
        }

        return $left;
    }

    /** Nine, where `found` is nine digits that pass the 11-test. */
    private static function bsn(#[SensitiveParameter] string $found): ?int
    {
        if (\strlen($found) !== 9 || strspn($found, '0123456789') !== 9) {
            return null;
        }
        $sum = 0;
        foreach (self::BSN_WEIGHTS as $at => $weight) {
            $sum += (int) $found[$at] * $weight;
        }

        return $sum % 11 === 0 && trim($found, '0') !== '' ? 9 : null;
    }
}

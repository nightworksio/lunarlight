<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * Reading an amount out of the notation a format writes it in.
 *
 * Every format has its own: a period or a comma for the decimal, digits grouped or not, a sign in
 * front or a column beside it. Each reader names the one notation its format uses and nothing else
 * is accepted, because a figure read loosely is a figure read wrong: `12,50` taken for period
 * notation loses its comma and books a hundred times the money. The digits are counted into minor
 * units at the scale of the row's own currency, and a figure too wide is a refusal.
 *
 * @internal
 */
final class Amount
{
    /**
     * The glyphs a figure carries where a hyphen-minus belongs once it has been through a
     * spreadsheet or a PDF. Dropped as decoration, each would turn a debit into a credit.
     */
    private const array MINUS_GLYPHS = ["\u{2212}", "\u{2013}", "\u{2014}", "\u{FE63}", "\u{FF0D}"];

    /** What surrounds a figure without being part of it. */
    private const array DECORATION = [' ', "\u{A0}", "\u{202F}", "\u{20AC}", '$', "\u{A3}", "\u{A5}"];

    /** The strict notation of a machine-written export: an optional sign, and `point` exactly. */
    public static function exact(
        #[SensitiveParameter]
        string $raw,
        #[SensitiveParameter]
        string $point,
        #[SensitiveParameter]
        string $currency,
    ): Money|Flaw {
        [$negative, $unsigned] = self::signed(Text::trim($raw));

        return self::fixed($negative, $unsigned, $point, $currency);
    }

    /**
     * The notation of a PayPal export: {@see self::exact()} with a comma, and the period that
     * groups thousands in the locale PayPal renders, taken out only of a figure that groups in
     * threes.
     */
    public static function grouped(
        #[SensitiveParameter]
        string $raw,
        #[SensitiveParameter]
        string $currency,
    ): Money|Flaw {
        [$negative, $unsigned] = self::signed(Text::trim($raw));
        $parts = self::cut($unsigned, ',');
        $whole = self::ungrouped($parts[0] ?? $unsigned, '.');
        if ($whole === null) {
            return self::fixed($negative, $unsigned, ',', $currency);
        }

        return self::fixed($negative, $parts === null ? $whole : "{$whole},{$parts[1]}", ',', $currency);
    }

    /** The SWIFT amount of an MT940 field: unsigned, a comma, and up to the currency's decimals. */
    public static function swift(#[SensitiveParameter] string $raw, #[SensitiveParameter] string $currency): Money|Flaw
    {
        $trimmed = Text::trim($raw);
        [$whole, $fraction] = self::cut($trimmed, ',') ?? [$trimmed, ''];
        if (\strlen($fraction) > Money::exponent($currency)) {
            return Flaw::Amount;
        }

        return self::count(false, $whole, $fraction, $currency);
    }

    /** The decimal of an ISO 20022 amount: unsigned, a period, and past the scale only zeros. */
    public static function xml(#[SensitiveParameter] string $raw, #[SensitiveParameter] string $currency): Money|Flaw
    {
        $trimmed = Text::trim($raw);
        [$whole, $fraction] = self::cut($trimmed, '.') ?? [$trimmed, ''];

        return self::count(false, $whole, $fraction, $currency);
    }

    /** The fifteen digits of a CODA amount: twelve whole and three decimals, whatever the currency. */
    public static function thousandths(
        #[SensitiveParameter]
        string $raw,
        #[SensitiveParameter]
        string $currency,
    ): Money|Flaw {
        if (\strlen($raw) !== 15) {
            return Flaw::Amount;
        }

        return self::count(false, substr($raw, 0, 12), substr($raw, 12), $currency);
    }

    /**
     * The notation of a CSV a person may have opened on the way: `decimal` is the profile's own
     * separator, and the other of `.` and `,` may group the whole digits in threes. Around the
     * figure it takes what a spreadsheet adds: brackets for a negative, a typographic minus, a
     * currency glyph and the spaces of a locale. A fraction longer than the currency's is rounded
     * half up.
     */
    public static function loose(
        #[SensitiveParameter]
        string $cell,
        #[SensitiveParameter]
        string $decimal,
        #[SensitiveParameter]
        string $currency,
    ): Money|Flaw {
        $trimmed = Text::trim($cell);
        $bracketed = \strlen($trimmed) >= 2 && str_starts_with($trimmed, '(') && str_ends_with($trimmed, ')');
        $inner = $bracketed ? substr($trimmed, 1, -1) : $trimmed;
        $plain = '';
        foreach (Text::characters($inner) as $glyph) {
            if (!\in_array($glyph, self::DECORATION, true)) {
                $plain .= \in_array($glyph, self::MINUS_GLYPHS, true) ? '-' : $glyph;
            }
        }
        [$minus, $unsigned] = self::signed($plain);
        $parts = self::cut($unsigned, $decimal);
        if ($parts !== null && $parts[1] === '') {
            return Flaw::Amount;
        }
        [$written, $fraction] = $parts ?? [$unsigned, ''];
        $whole = self::ungrouped($written, $decimal === ',' ? '.' : ',') ?? $written;
        if (!Text::digits($fraction)) {
            return Flaw::Amount;
        }
        $scale = Money::exponent($currency);
        $floor = self::count(false, $whole, substr($fraction, 0, $scale), $currency);
        if ($floor instanceof Flaw) {
            return $floor;
        }
        $guard = $fraction[$scale] ?? '';
        $rounded = $guard >= '5' ? Money::of($floor->minor + 1, $currency) : $floor;
        if ($rounded === null) {
            return Flaw::OutOfRange;
        }

        return $bracketed || $minus ? $rounded->negated() : $rounded;
    }

    /**
     * `whole` and `fraction` counted into minor units of `currency`. A fraction shorter than the
     * currency's is padded; one longer is refused unless what runs past the scale is zeros.
     */
    private static function count(
        bool $negative,
        #[SensitiveParameter]
        string $whole,
        #[SensitiveParameter]
        string $fraction,
        #[SensitiveParameter]
        string $currency,
    ): Money|Flaw {
        $scale = Money::exponent($currency);
        [$kept, $excess] = [substr($fraction, 0, $scale), substr($fraction, $scale)];
        if ($whole === '' || !Text::digits($whole) || !Text::digits($kept) || trim($excess, '0') !== '') {
            return Flaw::Amount;
        }
        $minor = 0;
        foreach (str_split($whole . str_pad($kept, $scale, '0')) as $digit) {
            $minor = $minor * 10 + (int) $digit;
            // Past the most, it only grows, so it is refused before it is no longer exact.
            if ($minor > Money::MOST_MINOR) {
                return Flaw::OutOfRange;
            }
        }

        return Money::of($negative ? -$minor : $minor, $currency) ?? Flaw::OutOfRange;
    }

    /**
     * A leading `+` or `-` taken off `raw`, and whether it was the minus.
     *
     * @return array{bool, string}
     */
    private static function signed(#[SensitiveParameter] string $raw): array
    {
        if (str_starts_with($raw, '-')) {
            return [true, substr($raw, 1)];
        }

        return [false, str_starts_with($raw, '+') ? substr($raw, 1) : $raw];
    }

    /**
     * `whole` without its group marks, where it is digits grouped in threes by `mark`: one to
     * three digits, then at least one group of exactly three.
     *
     * @param non-empty-string $mark
     */
    private static function ungrouped(#[SensitiveParameter] string $whole, #[SensitiveParameter] string $mark): ?string
    {
        $groups = explode($mark, $whole);
        $first = array_shift($groups);
        if (\strlen($first) < 1 || \strlen($first) > 3 || $groups === []) {
            return null;
        }
        foreach ($groups as $group) {
            if (\strlen($group) !== 3) {
                return null;
            }
        }
        $joined = $first . implode('', $groups);

        return Text::digits($joined) ? $joined : null;
    }

    /**
     * The part of `text` before the first `mark` and after it, or nothing where there is none.
     *
     * @return ?array{string, string}
     */
    private static function cut(#[SensitiveParameter] string $text, #[SensitiveParameter] string $mark): ?array
    {
        $at = strpos($text, $mark);

        return $at === false ? null : [substr($text, 0, $at), substr($text, $at + \strlen($mark))];
    }

    /**
     * An unsigned figure with exactly as many digits after `point` as the currency has decimals,
     * and no point at all for a currency without any.
     */
    private static function fixed(
        bool $negative,
        #[SensitiveParameter]
        string $unsigned,
        #[SensitiveParameter]
        string $point,
        #[SensitiveParameter]
        string $currency,
    ): Money|Flaw {
        $scale = Money::exponent($currency);
        $parts = self::cut($unsigned, $point);
        if ($parts !== null && \strlen($parts[1]) === $scale && $parts[1] !== '') {
            return self::count($negative, $parts[0], $parts[1], $currency);
        }
        if ($parts === null && $scale === 0) {
            return self::count($negative, $unsigned, '', $currency);
        }

        return Flaw::Amount;
    }
}

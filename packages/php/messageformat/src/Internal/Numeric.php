<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * The functions for numbers: `:number`, `:integer`, `:offset` and `:percent`.
 *
 * @internal
 */
final class Numeric
{
    /** How many digits after the decimal point are written when a message does not say, as in ICU and in JavaScript. */
    private const int FRACTION = 3;

    /** How many digits are written when a message asks for at least so many. */
    private const int SIGNIFICANT = 21;

    /** The increments there are, each of which is 1, 2, 5 or 25 with zeros. */
    private const array INCREMENTS = [
        '1', '2', '5', '10', '20', '25', '50', '100', '200', '250', '500', '1000', '2000', '2500', '5000',
    ];

    /** The options a number is given to another function with. */
    private const array KNOWN = [
        'maximumFractionDigits', 'maximumSignificantDigits', 'minimumFractionDigits', 'minimumIntegerDigits',
        'minimumSignificantDigits', 'roundingIncrement', 'roundingMode', 'roundingPriority', 'select',
        'signDisplay', 'trailingZeroDisplay', 'useGrouping',
    ];

    private const array MODES = [
        'ceil' => Decimal::CEIL,
        'floor' => Decimal::FLOOR,
        'halfCeil' => Decimal::HALF_CEIL,
        'halfFloor' => Decimal::HALF_FLOOR,
        'expand' => Decimal::EXPAND,
        'trunc' => Decimal::TRUNC,
        'halfExpand' => Decimal::HALF_EXPAND,
        'halfTrunc' => Decimal::HALF_TRUNC,
        'halfEven' => Decimal::HALF_EVEN,
    ];

    /** A number as it is when no function says how. Nothing is chosen by it. */
    public static function plain(Decimal $number, Tag $locale): Resolved
    {
        $asked = new Asked();
        $written = clone $number;
        self::round($asked, $written, 'number');

        return new Resolved($number, self::write($asked, $written), direction: self::direction($locale));
    }

    /** Which way what is written for this locale is read. */
    public static function direction(Tag $locale): string
    {
        return Locales::isRtl($locale) ? 'rtl' : 'ltr';
    }

    /**
     * `:number`, `:integer`, `:offset` and `:percent`.
     *
     * @return Resolved|string what the number resolves to, or the kind of error
     */
    public static function number(string $name, Call $call): Resolved|string
    {
        $operand = $call->operand;
        if ($operand === null || \is_array($operand->value)) {
            return 'bad_operand';
        }
        $number = \is_string($operand->value) ? Decimal::number($operand->value) : $operand->value;
        if ($number === null) {
            return 'bad_operand';
        }
        [$asked, $hidden] = self::asked($name, $operand, $call);
        if ($name === 'offset') {
            $number = self::offset($number, $call);
            if (\is_string($number)) {
                return $number;
            }
        } elseif ($name === 'integer') {
            $number = $number->rounded();
        }
        $written = clone $number;
        if ($name === 'percent') {
            $written->multiplyPow10(2);
        }
        self::round($asked, $written, $name);
        $chooses = self::keys($asked, $written, $call->locale);
        $text = self::write($asked, $written);
        if ($name === 'percent') {
            $text = str_replace('0', $text, Locales::find('percent', $call->locale) ?? '0%');
        }
        ksort($asked->options, SORT_STRING);

        return new Resolved(
            $number,
            $text,
            options: $asked->options,
            chooses: $hidden ? null : $chooses,
            direction: self::direction($call->locale),
            errors: $asked->errors,
        );
    }

    /**
     * The options a number is asked for with, its own before those of the function before it.
     * And whether nothing can be chosen by it.
     *
     * @return array{Asked, bool}
     */
    private static function asked(string $name, Resolved $operand, Call $call): array
    {
        $unknown = match ($name) {
            'integer' => ['maximumFractionDigits', 'minimumFractionDigits', 'minimumSignificantDigits'],
            'percent' => ['minimumIntegerDigits', 'roundingIncrement', 'select'],
            default => [],
        };
        $asked = new Asked();
        // An option no function has is left out, or a long row of declarations would have ever
        // more of them.
        foreach (array_diff(self::KNOWN, $unknown) as $option) {
            $value = $call->options[$option] ?? $operand->options[$option] ?? null;
            if ($value !== null) {
                $asked->options[$option] = $value;
            }
        }
        // How to choose is written where the variants are, or a translator could not know which
        // keys there can be.
        $elsewhere = (isset($operand->options['select']) || \in_array('select', $call->variable, true))
            && !\in_array('select', $unknown, true);
        if ($elsewhere) {
            unset($asked->options['select']);
            $asked->errors[] = 'bad_option';
        }

        return [$asked, $elsewhere];
    }

    /** An option that is a small number of digits. */
    private static function digits(Asked $asked, string $name): ?int
    {
        return $asked->take(
            $name,
            static fn(
                #[SensitiveParameter]
                string $value,
            ): ?array => self::small($value) === null ? null : [self::small($value)],
        )[0]
            ?? null;
    }

    /** Rounds a number to what is written of it, zeros included. */
    private static function round(Asked $asked, Decimal $number, string $name): void
    {
        $fraction = $name === 'integer' || $name === 'percent' ? 0 : self::FRACTION;
        $least = self::digits($asked, 'minimumFractionDigits') ?? 0;
        $most = max(self::digits($asked, 'maximumFractionDigits') ?? $fraction, $least);
        $byFraction = [-$most, -$least];
        $first = $number->start() + 1;
        $leastSignificant = self::digits($asked, 'minimumSignificantDigits');
        $mostSignificant = self::digits($asked, 'maximumSignificantDigits');
        $bySignificant = null;
        if ($leastSignificant !== null || $mostSignificant !== null) {
            $leastSignificant ??= 1;
            $bySignificant = [
                $first - max($mostSignificant ?? self::SIGNIFICANT, $leastSignificant),
                $first - $leastSignificant,
            ];
        }
        $priority = $asked->pick(
            'roundingPriority',
            ['auto' => null, 'morePrecision' => true, 'lessPrecision' => false],
        );
        [$end, $zeros] = match (true) {
            $bySignificant === null => $byFraction,
            ($priority[0] ?? null) === null => $bySignificant,
            $priority[0] => min($bySignificant, $byFraction),
            default => max($bySignificant, $byFraction),
        };
        [$increment, $power] = $asked->take('roundingIncrement', self::increment(...))[0] ?? [1, 0];
        $mode = $asked->pick('roundingMode', self::MODES)[0] ?? Decimal::HALF_EXPAND;
        $number->round($end + $power, $mode, $increment);
        $number->trimEnd();
        $number->padEnd($zeros);
        $strip = $asked->pick('trailingZeroDisplay', ['auto' => false, 'stripIfInteger' => true]);
        if ($strip !== null && $strip[0]) {
            $number->trimEndIfInteger();
        }
    }

    /**
     * The keys a number chooses: itself, then its plural category.
     *
     * @return list<string>
     */
    private static function keys(Asked $asked, Decimal $number, Tag $locale): array
    {
        $rules = $asked->pick('select', ['plural' => 'cardinal', 'ordinal' => 'ordinal', 'exact' => null]);
        $rules = $rules === null ? 'cardinal' : $rules[0];
        $keys = [$number->shortest()];
        if ($rules !== null) {
            $keys[] = ($rules === 'ordinal' ? Plural::ordinal($locale) : Plural::cardinal($locale))->category($number);
        }

        return $keys;
    }

    private static function write(Asked $asked, Decimal $number): string
    {
        $number->padStart(self::digits($asked, 'minimumIntegerDigits') ?? 1);
        $sign = $asked->pick('signDisplay', array_combine(
            ['auto', 'always', 'exceptZero', 'negative', 'never'],
            ['auto', 'always', 'exceptZero', 'negative', 'never'],
        ));
        $number->signDisplay($sign[0] ?? 'auto');
        // How the digits are grouped is the locale's, which only the extension writes: here a
        // number has plain digits, whatever is asked.
        $asked->pick('useGrouping', ['auto' => true, 'always' => true, 'never' => true, 'min2' => true]);

        return (string) $number;
    }

    /**
     * The number an `:offset` makes of `number`.
     *
     * @return Decimal|string the number, or the kind of error
     */
    private static function offset(Decimal $number, Call $call): Decimal|string
    {
        $add = $call->options['add'] ?? null;
        $subtract = $call->options['subtract'] ?? null;
        $offset = match (true) {
            $add !== null && $subtract === null => self::small($add),
            $add === null && $subtract !== null => self::small($subtract) === null ? null : -self::small($subtract),
            default => null,
        };
        if ($offset === null) {
            return 'bad_option';
        }

        return $number->plus($offset) ?? 'unsupported_operation';
    }

    /** A number from 0 to 99, written without anything around it. */
    private static function small(#[SensitiveParameter] string $text): ?int
    {
        return preg_match('/^(?:0|[1-9][0-9]?)$/D', $text) === 1 ? (int) $text : null;
    }

    /**
     * An increment, and the zeros after it.
     *
     * @return ?array{array{int, int}}
     */
    private static function increment(#[SensitiveParameter] string $text): ?array
    {
        if (!\in_array($text, self::INCREMENTS, true)) {
            return null;
        }
        $increment = (int) rtrim($text, '0');

        return [[$increment === 1 ? 1 : $increment, substr_count($text, '0')]];
    }
}

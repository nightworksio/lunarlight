<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Lunarlight\MessageFormat\Internal\Decimal;
use Lunarlight\MessageFormat\Internal\Given;
use Lunarlight\MessageFormat\Internal\Plural;
use SensitiveParameter;
use TypeError;
use ValueError;

/**
 * The plural rules of a locale, CLDR's: cardinal (`1 file`) or ordinal (`1st`). A language CLDR
 * has no rules for has `other` alone.
 */
final readonly class PluralRules
{
    private function __construct(private Plural $rules) {}

    /**
     * The rules by which `locale` counts.
     *
     * @throws ValueError where `locale` is no language tag
     */
    public static function cardinal(#[SensitiveParameter] string $locale): self
    {
        return new self(Plural::cardinal(Language::tag($locale)));
    }

    /**
     * The rules by which `locale` orders.
     *
     * @throws ValueError where `locale` is no language tag
     */
    public static function ordinal(#[SensitiveParameter] string $locale): self
    {
        return new self(Plural::ordinal(Language::tag($locale)));
    }

    /**
     * The category of `number`, such as `one` or `other`. A string is read as MF2 writes a
     * number, so `1.0` is not `1`.
     *
     * @throws ValueError|TypeError where `number` is none
     */
    public function category(#[SensitiveParameter] int|float|string|Number $number): string
    {
        $value = Given::value($number);
        if (\is_string($value)) {
            $value = Decimal::number($value) ?? throw new ValueError("{$value} is not a number");
        }
        \assert($value instanceof Decimal, 'an int, a float and a Number are read as a decimal, and a list is none');

        return $this->rules->category($value);
    }

    /**
     * Its categories, each with the first number it is for, by name, in the order of CLDR: zero,
     * one, two, few, many and other. One that is for fractions alone has a fraction there.
     *
     * @return array<string, string>
     */
    public function categories(): array
    {
        return array_column($this->rules->categories(), 1, 0);
    }

    /**
     * Its categories, each with CLDR's samples of the numbers it is for, by name, in the order of
     * CLDR, so that an editor can show them beside the field of each: `one` in Russian is for 1,
     * 21, 31 and more, and `few` for 2 to 4, 22 to 24 and more. Each kind has at most 8, in CLDR's
     * order; one CLDR writes with an exponent, as `1c6`, is left out, since a number of a message
     * has none.
     *
     * @return array<string, Samples>
     */
    public function samples(): array
    {
        $samples = [];
        foreach ($this->rules->samples() as [$category, $integers, $moreIntegers, $decimals, $moreDecimals]) {
            $samples[$category] = Samples::written($integers, $moreIntegers, $decimals, $moreDecimals);
        }

        return $samples;
    }
}

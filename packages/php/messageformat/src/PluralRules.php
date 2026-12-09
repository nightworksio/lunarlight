<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use LogicException;
use Lunarlight\Bytes\Extension;
use Lunarlight\MessageFormat\Internal\Decimal;
use Lunarlight\MessageFormat\Internal\Given;
use Lunarlight\MessageFormat\Internal\Plural;
use Lunarlight\Native\MessageFormat\PluralRules as NativeRules;
use SensitiveParameter;
use TypeError;
use ValueError;

/**
 * The plural rules of a locale, CLDR's: cardinal (`1 file`) or ordinal (`1st`). A language CLDR
 * has no rules for has `other` alone.
 */
final readonly class PluralRules
{
    private function __construct(private ?Plural $rules, private ?NativeRules $native) {}

    /**
     * The rules by which `locale` counts.
     *
     * @throws ValueError where `locale` is no language tag
     */
    public static function cardinal(#[SensitiveParameter] string $locale): self
    {
        if (Extension::answers('messageformat')) {
            Language::tag($locale);

            return new self(null, NativeRules::cardinal($locale));
        }

        return new self(Plural::cardinal(Language::tag($locale)), null);
    }

    /**
     * The rules by which `locale` orders.
     *
     * @throws ValueError where `locale` is no language tag
     */
    public static function ordinal(#[SensitiveParameter] string $locale): self
    {
        if (Extension::answers('messageformat')) {
            Language::tag($locale);

            return new self(null, NativeRules::ordinal($locale));
        }

        return new self(Plural::ordinal(Language::tag($locale)), null);
    }

    /**
     * The category of `number`, such as `one` or `other`. A string is read as MF2 writes a
     * number, so `1.0` is not `1`.
     *
     * @throws ValueError|TypeError where `number` is none
     */
    public function category(#[SensitiveParameter] int|float|string|Number $number): string
    {
        if ($this->native !== null) {
            return $this->native->category($number instanceof Number ? $number->native() : $number);
        }
        $value = Given::value($number);
        if (\is_string($value)) {
            $value = Decimal::number($value) ?? throw new ValueError("{$value} is not a number");
        }
        \assert($value instanceof Decimal, 'an int, a float and a Number are read as a decimal, and a list is none');

        return $this->own()->category($value);
    }

    /**
     * Its categories, each with the first number it is for, by name, in the order of CLDR: zero,
     * one, two, few, many and other. One that is for fractions alone has a fraction there.
     *
     * @return array<string, string>
     */
    public function categories(): array
    {
        if ($this->native !== null) {
            /** @var array<string, string> $categories */
            $categories = $this->native->categories();

            $ordered = [];
            foreach (Plural::CATEGORIES as $category) {
                if (isset($categories[$category])) {
                    $ordered[$category] = $categories[$category];
                }
            }

            return $ordered;
        }

        return array_column($this->own()->categories(), 1, 0);
    }

    private function own(): Plural
    {
        return $this->rules ?? throw new LogicException('rules of their own are the package\'s');
    }
}

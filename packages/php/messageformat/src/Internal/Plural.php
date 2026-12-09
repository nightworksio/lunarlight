<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use Lunarlight\Locale\Tag;
use SensitiveParameter;

/**
 * The rules of a language for which form of a word goes with a number, CLDR's for every
 * language that has any.
 *
 * @internal
 */
final readonly class Plural
{
    /** Every category there is, in its order. */
    public const array CATEGORIES = ['zero', 'one', 'two', 'few', 'many', 'other'];

    /** The digits of a number that is too long to be held, as the rules ask of it: its end, with a 1 before it. */
    private const int LONG = 1_000_000_000;

    private function __construct(#[SensitiveParameter] private string $rules) {}

    /** The rules for how many there are: 1 file, 2 files. */
    public static function cardinal(Tag $locale): self
    {
        return self::of('cardinal', $locale);
    }

    /** The rules for which one it is: the 1st, the 2nd. */
    public static function ordinal(Tag $locale): self
    {
        return self::of('ordinal', $locale);
    }

    /**
     * The rules of `locale`, or of `und`, which a language CLDR has no rules for has: `other`
     * alone.
     */
    private static function of(string $kind, Tag $locale): self
    {
        return new self(Locales::find($kind, $locale) ?? Locales::undetermined($kind) ?? 'other 0/');
    }

    /**
     * The form that goes with `number`. How it is written matters: some languages have another one
     * for 1.0 than for 1.
     */
    public function category(Decimal $number): string
    {
        $written = ltrim((string) $number, '-');
        [$whole, $fraction] = array_pad(explode('.', $written, 2), 2, '');
        $operands = [
            'i' => self::digits($whole),
            'v' => \strlen($fraction),
            'f' => self::digits($fraction),
            't' => self::digits(rtrim($fraction, '0')),
        ];
        foreach ($this->rules() as [$category, , $rule]) {
            if (self::fits($operands, $rule)) {
                return $category;
            }
        }

        return 'other';
    }

    /**
     * The forms the language has, each with the first number it is for. One that is for
     * fractions alone has a fraction there.
     *
     * @return list<array{string, string}>
     */
    public function categories(): array
    {
        $categories = [];
        foreach ($this->rules() as [$category, $samples]) {
            [$integers, $decimals] = array_pad(explode('/', $samples, 2), 2, '');
            $first = $integers !== '' ? $integers : $decimals;
            $categories[] = [$category, substr($first, 0, strcspn($first, ",~\u{2026}"))];
        }

        return $categories;
    }

    /**
     * The forms the language has, each with CLDR's samples of the numbers it is for: whole
     * numbers and numbers with a fraction, each as CLDR writes it, a number or a range
     * `first~last`, and whether CLDR's list goes on.
     *
     * @return list<array{string, list<string>, bool, list<string>, bool}>
     */
    public function samples(): array
    {
        $samples = [];
        foreach ($this->rules() as [$category, $field]) {
            [$integers, $decimals] = array_pad(explode('/', $field, 2), 2, '');
            $samples[] = [$category, ...self::listed($integers), ...self::listed($decimals)];
        }

        return $samples;
    }

    /**
     * The samples a field writes, with commas between them, and whether `…` after them says that
     * CLDR's list goes on.
     *
     * @return array{list<string>, bool}
     */
    private static function listed(#[SensitiveParameter] string $field): array
    {
        $more = str_ends_with($field, "\u{2026}");
        $entries = $more ? substr($field, 0, -\strlen("\u{2026}")) : $field;

        $kept = Lists::filter(
            explode(',', $entries),
            static fn(#[SensitiveParameter] string $entry): bool => $entry !== '',
        );

        return [array_values($kept), $more];
    }

    /**
     * The categories, their samples and their rules. `other` has no rule.
     *
     * @return list<array{string, string, string}>
     */
    private function rules(): array
    {
        $rules = [];
        foreach (explode(';', $this->rules) as $rule) {
            [$name, $samples, $condition] = array_pad(explode(' ', $rule, 3), 3, '');
            $rules[] = [$name, $samples, $condition];
        }

        return $rules;
    }

    /**
     * Whether the number fits a rule: one of the alternatives between `|`, of which all that is
     * between `&` must be so. `other` has no rule, and fits none.
     *
     * @param array{i: int, v: int, f: int, t: int} $operands
     */
    private static function fits(#[SensitiveParameter] array $operands, string $rule): bool
    {
        return $rule !== '' && Lists::any(
            explode('|', $rule),
            static fn(
                #[SensitiveParameter]
                string $all,
            ): bool => Lists::all(
                explode('&', $all),
                static fn(#[SensitiveParameter] string $one): bool => self::holds($operands, $one),
            ),
        );
    }

    /**
     * Whether a comparison such as `n%10=2..4,9` is so.
     *
     * @param array{i: int, v: int, f: int, t: int} $operands
     */
    private static function holds(#[SensitiveParameter] array $operands, #[SensitiveParameter] string $comparison): bool
    {
        [$left, $right] = explode('=', $comparison, 2);
        $differs = str_ends_with($left, '!');
        [$operand, $modulus] = array_pad(explode('%', rtrim($left, '!'), 2), 2, '0');
        $value = match ($operand) {
            'n', 'i' => $operands['i'],
            'v' => $operands['v'],
            'f' => $operands['f'],
            't' => $operands['t'],
            // How many zeros a short form such as "2M" leaves out: none.
            default => 0,
        };
        if ((int) $modulus !== 0) {
            $value %= (int) $modulus;
        }
        $among = Lists::any(explode(',', $right), static function (
            #[SensitiveParameter]
            string $range,
        ) use ($value): bool {
            [$first, $last] = array_pad(explode('..', $range, 2), 2, $range);

            return (int) $first <= $value && $value <= (int) $last;
        });
        // A fraction is none of the whole numbers.
        $whole = $operand !== 'n' || $operands['t'] === 0;

        return ($among && $whole) !== $differs;
    }

    /** The digits as a number, or the end of those of one that is too long, with a 1 before it. */
    private static function digits(#[SensitiveParameter] string $text): int
    {
        $number = 0;
        foreach (str_split($text) as $digit) {
            $number = $number * 10 + (int) $digit;
            if ($number >= self::LONG) {
                $number = $number % self::LONG + self::LONG;
            }
        }

        return $number;
    }
}

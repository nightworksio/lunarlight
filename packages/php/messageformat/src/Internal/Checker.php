<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Locale\Tag;
use Lunarlight\Named\Nearest;
use SensitiveParameter;

/**
 * What is wrong with a message that can be read: as a message of its language, and as a
 * translation. A finding is its kind, the name it is about and its place.
 *
 * @internal
 */
final class Checker
{
    /** @var list<array{end: int, kind: string, meant: ?string, name: string, start: int}> */
    private array $findings = [];

    /**
     * How a variant is chosen by each declared variable that is a number: by the rules, or by
     * nothing but numbers where there are none, and whether it is never a fraction.
     *
     * @var array<string, array{?Plural, bool}>
     */
    private array $declared = [];

    private function __construct(private readonly Plural $cardinal, private readonly Plural $ordinal) {}

    /**
     * What is wrong with the message in the language it is written in: its plural categories,
     * and markup that is not paired.
     *
     * @return list<array{end: int, kind: string, meant: ?string, name: string, start: int}> by name in order
     */
    public static function check(Tree $message, Tag $locale): array
    {
        $checker = new self(Plural::cardinal($locale), Plural::ordinal($locale));
        foreach ($message->declarations as $declaration) {
            $numbers = $checker->numbers($declaration->value);
            if ($numbers !== null) {
                $checker->declared[$declaration->name] = $numbers;
            }
        }
        $checker->pattern($message->pattern);

        return $checker->findings;
    }

    /**
     * What is wrong with `message` as a translation of `source`: its arguments, what it takes
     * them for, and its markup.
     *
     * @return list<array{end: int, kind: string, meant: ?string, name: string, start: int}> by name in order
     */
    public static function compare(Tree $message, Tree $source): array
    {
        $findings = [];
        $find = static function (string $kind, string $name, int $start, int $end) use (&$findings): void {
            $findings[] = ['end' => $end, 'kind' => $kind, 'meant' => null, 'name' => $name, 'start' => $start];
        };
        $needed = array_column(Needs::of($message), null, 'name');
        $known = array_column(Needs::of($source), null, 'name');
        foreach ($known as $argument) {
            if (!isset($needed[$argument['name']])) {
                $find('missing_argument', $argument['name'], $argument['start'], $argument['end']);
            }
        }
        foreach ($needed as $argument) {
            $there = $known[$argument['name']] ?? null;
            if ($there === null) {
                $find('unknown_argument', $argument['name'], $argument['start'], $argument['end']);
            } elseif (array_diff($argument['kinds'], $there['kinds']) !== []) {
                $find('other_argument_kind', $argument['name'], $argument['start'], $argument['end']);
            }
        }
        [$needed, $known] = [self::allMarks($message), self::allMarks($source)];
        foreach ($known as $name => [$start, $end]) {
            if (!isset($needed[$name])) {
                $find('missing_markup', (string) $name, $start, $end);
            }
        }
        foreach ($needed as $name => [$start, $end]) {
            if (!isset($known[$name])) {
                $find('unknown_markup', (string) $name, $start, $end);
            }
        }

        return $findings;
    }

    /**
     * Every markup of a message by its name, and where it is first.
     *
     * @return array<string, array{int, int}>
     */
    private static function allMarks(Tree $message): array
    {
        $found = [];
        $patterns = [$message->pattern];
        while ($patterns !== []) {
            $pattern = array_pop($patterns);
            foreach (Marks::of($pattern) as [, $name, $start, $end]) {
                if (!isset($found[$name]) || $start < $found[$name][0]) {
                    $found[$name] = [$start, $end];
                }
            }
            $patterns = [...$patterns, ...self::variants($pattern)];
        }
        ksort($found, SORT_STRING);

        return $found;
    }

    /**
     * The patterns a pattern chooses between.
     *
     * @param list<Text|Expression|Markup|Select> $pattern
     *
     * @return list<list<Text|Expression|Markup|Select>>
     */
    private static function variants(#[SensitiveParameter] array $pattern): array
    {
        $variants = [];
        foreach ($pattern as $part) {
            if ($part instanceof Select) {
                foreach ($part->variants as $variant) {
                    $variants[] = $variant->pattern;
                }
            }
        }

        return $variants;
    }

    /**
     * How a variant is chosen by this, when it is a number.
     *
     * @return ?array{?Plural, bool}
     */
    private function numbers(Expression $expression): ?array
    {
        $function = $expression->function;
        if ($function === null) {
            $operand = $expression->operand;

            return $operand !== null && $operand->variable ? $this->declared[$operand->value] ?? null : null;
        }
        $whole = match ($function->name) {
            'number', 'offset', 'percent' => false,
            'integer' => true,
            default => null,
        };
        if ($whole === null) {
            return null;
        }
        $select = null;
        foreach ($function->options as $option) {
            if ($option->name === 'select') {
                $select = $option->value;
                break;
            }
        }
        $how = $select !== null && !$select->variable ? $select->value : null;
        $rules = match ($how) {
            'exact' => null,
            'ordinal' => $this->ordinal,
            default => $this->cardinal,
        };

        return [$rules, $whole];
    }

    /** @param list<Text|Expression|Markup|Select> $pattern */
    private function pattern(#[SensitiveParameter] array $pattern): void
    {
        foreach (Marks::unpaired(Marks::of($pattern)) as [, $name, $start, $end]) {
            $this->find('unpaired_markup', $name, $start, $end);
        }
        foreach ($pattern as $part) {
            if ($part instanceof Select) {
                foreach ($part->selectors as $at => $selector) {
                    $numbers = $this->numbers($selector);
                    if ($numbers !== null) {
                        $this->keys($part, $at, $numbers);
                    }
                }
            }
        }
        foreach (self::variants($pattern) as $variant) {
            $this->pattern($variant);
        }
    }

    /**
     * Checks the keys for the selector that is at `at`.
     *
     * @param array{?Plural, bool} $numbers
     */
    private function keys(Select $select, int $at, #[SensitiveParameter] array $numbers): void
    {
        [$rules, $whole] = $numbers;
        $has = $rules?->categories() ?? [];
        $seen = [];
        foreach ($select->variants as $variant) {
            $key = $variant->keys[$at] ?? null;
            if ($key === null || isset($seen[$key])) {
                continue;
            }
            $seen[$key] = true;
            if (Decimal::isNumber($key)) {
                continue;
            }
            if (!\in_array($key, Plural::CATEGORIES, true)) {
                $meant = Nearest::to($key, Plural::CATEGORIES);
                $this->find('bad_variant_key', $key, $variant->start, $variant->end, $meant);
            } elseif (!\in_array($key, array_column($has, 0), true)) {
                $this->find('unused_category', $key, $variant->start, $variant->end);
            }
        }
        foreach ($has as [$category, $number]) {
            $fractions = $whole && str_contains($number, '.');
            $covered = isset($seen[$number]) && $rules !== null && self::covers($rules, $category, $seen);
            $there = $category === 'other' || isset($seen[$category]);
            if (!$there && !$covered && !$fractions) {
                $this->find('missing_category', $category, $select->start, $select->end);
            }
        }
    }

    /** A finding, and where its name is a slip of one there is, the one it most likely meant. */
    private function find(string $kind, string $name, int $start, int $end, ?string $meant = null): void
    {
        $this->findings[] = ['end' => $end, 'kind' => $kind, 'meant' => $meant, 'name' => $name, 'start' => $start];
    }

    /**
     * Whether there is a key for each whole number of a category. A category with a number in
     * every hundred has one in the first two.
     *
     * @param array<array-key, true> $seen
     */
    private static function covers(
        Plural $rules,
        #[SensitiveParameter]
        string $category,
        #[SensitiveParameter]
        array $seen,
    ): bool {
        for ($number = 0; $number < 200; ++$number) {
            if ($rules->category(Decimal::integer($number)) === $category && !isset($seen[$number])) {
                return false;
            }
        }

        return true;
    }
}

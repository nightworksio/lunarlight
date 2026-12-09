<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * The arguments a message needs: by name, what it takes each for, and where it first needs it.
 *
 * @internal
 */
final class Needs
{
    /** What a message takes an argument for, in their order. */
    private const array KINDS = ['text', 'number', 'date_time'];

    /** @var array<string, array{name: string, kinds: array<string, true>, start: int, end: int}> */
    private array $found = [];

    /**
     * The variables the message makes itself. One that is only another name for an argument has
     * that argument here.
     *
     * @var array<string, ?string>
     */
    private array $locals = [];

    /** @return list<array{name: string, kinds: list<string>, start: int, end: int}> */
    public static function of(Tree $message): array
    {
        $needs = new self();
        foreach ($message->declarations as $declaration) {
            $needs->expression($declaration->value);
            if (!$declaration->input) {
                $needs->locals[$declaration->name] = $needs->about($declaration->value);
            }
        }
        $needs->pattern($message->pattern);
        ksort($needs->found, SORT_STRING);
        $found = [];
        foreach ($needs->found as $argument) {
            $kinds = array_values(
                array_filter(self::KINDS, static fn(string $kind): bool => isset($argument['kinds'][$kind])),
            );
            $found[] = [
                'name' => $argument['name'],
                'kinds' => $kinds,
                'start' => $argument['start'],
                'end' => $argument['end'],
            ];
        }

        return $found;
    }

    /** What a function takes. */
    private static function kind(?Annotation $function): ?string
    {
        return match ($function?->name) {
            'string' => 'text',
            'number', 'integer', 'offset', 'percent', 'currency', 'unit', 'icu:number', 'icu:spellout', 'icu:ordinal',
            'icu:duration' => 'number',
            'date', 'time', 'datetime', 'icu:date', 'icu:time' => 'date_time',
            default => null,
        };
    }

    /** The argument a variable is, if it is one. */
    private function argument(string $name): ?string
    {
        return \array_key_exists($name, $this->locals) ? $this->locals[$name] : $name;
    }

    /** The argument this is only another name for. */
    private function about(Expression $expression): ?string
    {
        $operand = $expression->operand;

        return $operand !== null && $operand->variable && $expression->function === null
            ? $this->argument($operand->value)
            : null;
    }

    /** @param list<Text|Expression|Markup|Select> $pattern */
    private function pattern(#[SensitiveParameter] array $pattern): void
    {
        foreach ($pattern as $part) {
            if ($part instanceof Expression) {
                $this->expression($part);
            } elseif ($part instanceof Markup) {
                $this->options($part->options);
            } elseif ($part instanceof Select) {
                foreach ($part->selectors as $selector) {
                    $this->expression($selector);
                }
                foreach ($part->variants as $variant) {
                    $this->pattern($variant->pattern);
                }
            }
        }
    }

    private function expression(Expression $expression): void
    {
        if ($expression->operand !== null) {
            $this->operand(
                $expression->operand,
                self::kind($expression->function),
                $expression->start,
                $expression->end,
            );
        }
        $this->options($expression->function->options ?? []);
    }

    /** @param list<Setting> $options */
    private function options(#[SensitiveParameter] array $options): void
    {
        foreach ($options as $option) {
            $this->operand($option->value, null, $option->start, $option->end);
        }
    }

    private function operand(Operand $operand, ?string $kind, int $start, int $end): void
    {
        $name = $operand->variable ? $this->argument($operand->value) : null;
        if ($name === null) {
            return;
        }
        $this->found[$name] ??= ['name' => $name, 'kinds' => [], 'start' => $start, 'end' => $end];
        if ($kind !== null) {
            $this->found[$name]['kinds'][$kind] = true;
        }
    }
}

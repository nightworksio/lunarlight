<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * What must be true of a whole message, however it was written.
 *
 * @internal
 */
final class Valid
{
    /** @var list<Mistake> */
    private array $errors = [];

    /** @var array<string, true> the variables that were declared, or used before they could be */
    private array $seen = [];

    /** @var array<string, true> the variables something can be chosen by */
    private array $annotated = [];

    /**
     * Everything the message breaks of the rules of MF2 for a whole message.
     *
     * @param list<Declaration> $declarations
     * @param list<Text|Expression|Markup|Select> $pattern
     *
     * @return list<Mistake>
     */
    public static function check(#[SensitiveParameter] array $declarations, #[SensitiveParameter] array $pattern): array
    {
        $valid = new self();
        foreach ($declarations as $declaration) {
            $valid->declaration($declaration);
        }
        $valid->pattern($pattern);

        return $valid->errors;
    }

    private function declaration(Declaration $declaration): void
    {
        $value = $declaration->value;
        $this->expression($value);
        $used = array_map(static fn(Setting $option): Operand => $option->value, $value->function->options ?? []);
        if ($value->operand !== null && !$declaration->input) {
            $used[] = $value->operand;
        }
        foreach ($used as $operand) {
            if ($operand->variable) {
                $this->seen[$operand->value] = true;
            }
        }
        if (isset($this->seen[$declaration->name])) {
            $this->errors[] = new Mistake('duplicate_declaration', $declaration->start, $declaration->end);
        }
        $this->seen[$declaration->name] = true;
        if ($this->isAnnotated($value)) {
            $this->annotated[$declaration->name] = true;
        }
    }

    private function isAnnotated(Expression $expression): bool
    {
        $operand = $expression->operand;

        return $expression->function !== null
            || ($operand !== null && $operand->variable && isset($this->annotated[$operand->value]));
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
                $this->select($part);
            }
        }
    }

    private function expression(Expression $expression): void
    {
        $this->options($expression->function->options ?? []);
    }

    /** @param list<Setting> $options */
    private function options(#[SensitiveParameter] array $options): void
    {
        $names = [];
        foreach ($options as $option) {
            if (isset($names[$option->name])) {
                $this->errors[] = new Mistake('duplicate_option_name', $option->start, $option->end);
            }
            $names[$option->name] = true;
        }
    }

    private function select(Select $select): void
    {
        foreach ($select->selectors as $selector) {
            if (!$this->isAnnotated($selector)) {
                $this->errors[] = new Mistake('missing_selector_annotation', $selector->start, $selector->end);
            }
        }
        $known = [];
        foreach ($select->variants as $variant) {
            if (\count($variant->keys) !== \count($select->selectors)) {
                $this->errors[] = new Mistake('variant_key_mismatch', $variant->start, $variant->end);
            }
            // A key is text or every value, so the keys are told apart by each's JSON.
            $keys = json_encode($variant->keys, JSON_THROW_ON_ERROR);
            if (isset($known[$keys])) {
                $this->errors[] = new Mistake('duplicate_variant', $variant->start, $variant->end);
            }
            $known[$keys] = $variant->keys;
            $this->pattern($variant->pattern);
        }
        if (
            !Lists::any(
                $known,
                static fn(
                    #[SensitiveParameter]
                    array $keys,
                ): bool => Lists::all($keys, static fn(
                    #[SensitiveParameter]
                    ?string $key,
                ): bool => $key === null),
            )
        ) {
            $this->errors[] = new Mistake('missing_fallback_variant', $select->start, $select->end);
        }
    }
}

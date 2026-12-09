<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * A value a caller writes as JSON, as the Rust crate's `New` is: `null`, a bool, a number spelled as
 * it is to be written, a string, an array, an object whose members keep their order and a key given
 * twice, or a value written as JSON already. A dump shows its kind alone: it may be a credential on
 * its way into a file.
 */
final readonly class NewValue
{
    /**
     * The text of a number, a string or a raw value, and an object's keys with their values, kept
     * in a `SensitiveParameterValue`, so that neither `var_export` nor a cast to an array shows them.
     */
    private SensitiveParameterValue $held;

    /**
     * @param 'null'|'bool'|'number'|'string'|'array'|'object'|'raw' $kind
     * @param string $text a number as written, a string as it reads, or a raw value's text
     * @param list<NewValue> $items an array's items
     * @param list<array{string, NewValue}> $members an object's members
     */
    private function __construct(
        private string $kind,
        private bool $truth = false,
        #[SensitiveParameter]
        string $text = '',
        #[SensitiveParameter]
        private array $items = [],
        #[SensitiveParameter]
        array $members = [],
    ) {
        $this->held = new SensitiveParameterValue([$text, $members]);
    }

    /** `null`. */
    public static function null(): self
    {
        return new self('null');
    }

    /** `true` or `false`. */
    public static function bool(bool $value): self
    {
        return new self('bool', truth: $value);
    }

    /** A number, as it is to be written: `-0`, `12`, `1.50`, `6.02e23`. */
    public static function number(#[SensitiveParameter] string $written): self
    {
        return new self('number', text: $written);
    }

    /** A string, as it reads. */
    public static function string(#[SensitiveParameter] string $text): self
    {
        return new self('string', text: $text);
    }

    /** @param list<NewValue> $items */
    public static function array(#[SensitiveParameter] array $items): self
    {
        return new self('array', items: $items);
    }

    /**
     * An object of these, its members in this order; a key given twice is written twice.
     *
     * @param list<array{string, NewValue}> $members
     */
    public static function object(#[SensitiveParameter] array $members): self
    {
        return new self('object', members: $members);
    }

    /** A value written as JSON already, put in as it is. */
    public static function raw(#[SensitiveParameter] string $text): self
    {
        return new self('raw', text: $text);
    }

    /**
     * The value written as compact JSON, as `JSON.stringify` writes it and the Rust crate's
     * `New::compact` does: on one line with no space, an object's members in the order given, and
     * strings as {@see Json::quoted()} writes them. A number and a raw value are written as they are
     * given, unread.
     */
    public function compact(): string
    {
        /** @var array{string, list<array{string, NewValue}>} $held */
        $held = $this->held->getValue();
        [$text, $members] = $held;

        return match ($this->kind) {
            'null' => 'null',
            'bool' => $this->truth ? 'true' : 'false',
            'string' => Json::quoted($text),
            'number', 'raw' => $text,
            'array' => '['
                . implode(',', array_map(static fn(self $item): string => $item->compact(), $this->items))
                . ']',
            'object' => '{' . implode(',', array_map(
                static fn(array $member): string => Json::quoted($member[0]) . ':' . $member[1]->compact(),
                $members,
            )) . '}',
        };
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind];
    }
}

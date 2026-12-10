<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use Lunarlight\Bytes\Lists;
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
     * The text of a number, a string or a raw value, an object's keys with their values and an
     * array's items, kept in a `SensitiveParameterValue`, so that neither `var_export` nor a cast
     * to an array shows them.
     */
    private SensitiveParameterValue $held;

    /**
     * @param 'null'|'bool'|'number'|'string'|'array'|'object'|'raw' $kind
     * @param string $text `true` or `false`, a number as written, a string as it reads, or a raw
     *                     value's text
     * @param list<NewValue> $items an array's items
     * @param list<array{string, NewValue}> $members an object's members
     */
    private function __construct(
        private string $kind,
        #[SensitiveParameter]
        string $text = '',
        #[SensitiveParameter]
        array $items = [],
        #[SensitiveParameter]
        array $members = [],
    ) {
        $this->held = new SensitiveParameterValue([$text, $members, $items]);
    }

    /** `null`. */
    public static function null(): self
    {
        return new self('null');
    }

    /** `true` or `false`. */
    public static function bool(bool $value): self
    {
        return new self('bool', text: $value ? 'true' : 'false');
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
     * An array of the strings `texts`, in their order, as the Rust crate's `New::strings` is.
     *
     * @param list<string> $texts
     */
    public static function strings(#[SensitiveParameter] array $texts): self
    {
        return self::array(Lists::map(self::string(...), $texts));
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
     *
     * The values are walked with a list of their own, and not by a call for each, so that an array
     * nested as deep as memory holds is written, as the crate writes it, and no depth reaches the
     * stack.
     */
    public function compact(): string
    {
        $written = '';
        // What is still to be written, its next part last: a value, or text written as it is.
        $left = [$this];
        while ($left !== []) {
            $next = array_pop($left);
            if (\is_string($next)) {
                $written .= $next;
                continue;
            }
            /** @var array{string, list<array{string, NewValue}>, list<NewValue>} $held */
            $held = $next->held->getValue();
            [$text, $members, $items] = $held;
            $parts = [];
            foreach ($next->kind === 'object' ? $members : $items as $at => $part) {
                if ($at > 0) {
                    $parts[] = ',';
                }
                if (\is_array($part)) {
                    $parts[] = Json::quoted($part[0]) . ':';
                    $part = $part[1];
                }
                $parts[] = $part;
            }
            $written .= match ($next->kind) {
                'null' => 'null',
                'string' => Json::quoted($text),
                'bool', 'number', 'raw' => $text,
                'array' => '[',
                'object' => '{',
            };
            if ($next->kind === 'array' || $next->kind === 'object') {
                $left[] = $next->kind === 'array' ? ']' : '}';
                for ($at = \count($parts) - 1; $at >= 0; $at--) {
                    $left[] = $parts[$at];
                }
            }
        }

        return $written;
    }

    /** @return array{kind: string} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind];
    }
}

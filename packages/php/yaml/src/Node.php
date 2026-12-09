<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Lunarlight\Yaml\Internal\Member;
use Lunarlight\Yaml\Internal\Reading;
use Lunarlight\Yaml\Internal\Stored;
use SensitiveParameter;
use SensitiveParameterValue;

/** A value of a document, and where it starts. */
final readonly class Node
{
    /**
     * The kind of the value: `null`, `bool`, `integer`, `float`, `string`, `sequence` or
     * `mapping`.
     *
     * @var 'null'|'bool'|'integer'|'float'|'string'|'sequence'|'mapping'
     */
    public string $kind;

    /**
     * Where the value starts, in bytes from the start of the text: at its anchor where it has one,
     * at its quote or its block mark, and for a block collection where its first item or key is
     * marked. A value written as nothing at all is at the `:` it follows, or where the text goes on
     * after its `-`. A value an alias names is where its anchor is, wherever the alias is.
     */
    public int $at;

    /**
     * The tag the value is written with, as it is written: `!secret`, `!!str`,
     * `!<tag:example.com,2026:x>`. Only a scalar has one, and only where {@see Options::$tags}
     * takes tags; such a scalar is text, whatever its tag says.
     */
    public ?string $tag;

    /** How a text value is written: plainly, in quotes or as a block. Null for any other value. */
    public ?Style $style;

    private SensitiveParameterValue $stored;

    /** @internal */
    public function __construct(#[SensitiveParameter] Stored $stored)
    {
        $this->kind = $stored->kind;
        $this->at = $stored->at;
        $this->tag = $stored->tag;
        $this->style = $stored->style;
        $this->stored = new SensitiveParameterValue($stored);
    }

    /**
     * What the value is: `null`, a bool, an int, a float, a string, a {@see Sequence} or a
     * {@see Mapping}.
     *
     * A scalar written without quotes is what the core schema of YAML 1.2 says it is; one written
     * in quotes or as a block is text. An integer is 64 bits, signed, and an integer and a float
     * are told apart by their type: `1` is `1`, and `1.0` is `1.0`.
     */
    public function value(): bool|int|float|string|Sequence|Mapping|null
    {
        /** @var Stored $stored */
        $stored = $this->stored->getValue();
        $value = $stored->value;
        if (!\is_array($value)) {
            return $value;
        }
        if ($stored->kind === 'sequence') {
            /** @var list<Stored> $value */
            return new Sequence($value);
        }

        /** @var array<array-key, Member> $value */
        return new Mapping($value);
    }

    /**
     * Where the value's own text starts in `text`, the text the document was read from: at its
     * quote or its block mark, past its anchor, its tag and the white space and comments that may
     * stand between them and it. A text value written as nothing after its properties, as
     * `a: !secret` is with tags taken, is where a new one would be written, after them. Any other
     * value is at {@see self::$at}.
     *
     * The document keeps no text, so a reader that shows where a value is written, past what only
     * labels it, hands the text back.
     */
    public function textAt(#[SensitiveParameter] string $text): int
    {
        /** @var Stored $stored */
        $stored = $this->stored->getValue();
        if ($stored->style === null) {
            return $stored->at;
        }
        if ($stored->style === Style::Plain && $stored->value === '') {
            // Only its own properties: what follows a value written as nothing may be the next key's.
            // Such a value is text only by its tag, so it has one, and its anchor where it has one.
            $count = $stored->anchored === true ? 2 : 1;

            return Reading::properties($text, $stored->at, $count)[1];
        }

        return Reading::own($text, $stored->at);
    }

    /** Whether the value is a null. */
    public function isNull(): bool
    {
        return $this->kind === 'null';
    }

    /** The bool, where the value is one. */
    public function asBool(): ?bool
    {
        $value = $this->value();

        return \is_bool($value) ? $value : null;
    }

    /** The integer, where the value is one. A float is none, whatever it says: `1.0` is not `1`. */
    public function asInt(): ?int
    {
        $value = $this->value();

        return \is_int($value) ? $value : null;
    }

    /** The float, where the value is one. An integer is none. */
    public function asFloat(): ?float
    {
        $value = $this->value();

        return \is_float($value) ? $value : null;
    }

    /**
     * The text, where the value is text. A number or a boolean is none: what should be text
     * whatever it says is written in quotes.
     */
    public function asString(): ?string
    {
        $value = $this->value();

        return \is_string($value) ? $value : null;
    }

    /** The value of the key `name`, where this is a mapping that has it. */
    public function get(#[SensitiveParameter] string $name): ?self
    {
        $value = $this->value();

        return $value instanceof Mapping ? $value->get($name) : null;
    }

    /** The item at `index`, from 0, where this is a sequence that has it. */
    public function item(int $index): ?self
    {
        $value = $this->value();

        return $value instanceof Sequence ? $value->get($index) : null;
    }

    /** @return array{kind: string, at: int} */
    public function __debugInfo(): array
    {
        return ['kind' => $this->kind, 'at' => $this->at];
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Lunarlight\Yaml\Internal\Member;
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

    private SensitiveParameterValue $stored;

    /** @internal */
    public function __construct(#[SensitiveParameter] Stored $stored)
    {
        $this->kind = $stored->kind;
        $this->at = $stored->at;
        $this->tag = $stored->tag;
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

        /** @var list<Member> $value */
        return new Mapping($value);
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

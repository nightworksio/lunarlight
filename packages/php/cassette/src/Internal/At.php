<?php

declare(strict_types=1);

namespace Lunarlight\Cassette\Internal;

use BackedEnum;
use Closure;
use Lunarlight\Cassette\ReadError;
use Lunarlight\Named\Nearest;
use SensitiveParameter;
use stdClass;

/**
 * A value in a cassette's file, and where it is.
 *
 * @internal
 */
final readonly class At
{
    public function __construct(
        #[SensitiveParameter]
        public mixed $value,
        #[SensitiveParameter]
        public string $path,
    ) {}

    public function wrong(#[SensitiveParameter] string $wanted): never
    {
        throw ReadError::invalid($this->path, $wanted);
    }

    private function fields(): stdClass
    {
        return $this->value instanceof stdClass ? $this->value : $this->wrong('an object');
    }

    /** The field `name`, where there is one. */
    public function optional(string $name): ?self
    {
        $fields = $this->fields();

        return property_exists($fields, $name) ? $this->at($name, $fields->{$name}) : null;
    }

    /** The field `name`. One that is missing is read as `null`, which no field may be. */
    public function field(string $name): self
    {
        return $this->optional($name) ?? $this->at($name, null);
    }

    /**
     * @template T
     *
     * @param Closure(self): T $item
     *
     * @return list<T>
     */
    public function list(Closure $item): array
    {
        if (!\is_array($this->value)) {
            $this->wrong('a list');
        }
        $read = [];
        // JSON's list is read as a list.
        foreach ($this->value as $index => $one) {
            $read[] = $item(new self($one, "{$this->path}[{$index}]"));
        }

        return $read;
    }

    /**
     * The text `read` makes something of.
     *
     * @template T
     *
     * @param Closure(string): (T|null) $read
     *
     * @return T
     */
    public function text(#[SensitiveParameter] string $wanted, Closure $read): mixed
    {
        $found = \is_string($this->value) ? $read($this->value) : null;

        return $found ?? $this->wrong($wanted);
    }

    /**
     * One of the names of the enum `named`; where the text is none of them, the refusal names the
     * one it most likely meant.
     *
     * @template T of BackedEnum
     *
     * @param class-string<T> $named
     *
     * @return T
     */
    public function name(#[SensitiveParameter] string $wanted, string $named): BackedEnum
    {
        if (!\is_string($this->value)) {
            $this->wrong($wanted);
        }
        $names = array_map(static fn(BackedEnum $one): string => (string) $one->value, $named::cases());

        return $named::tryFrom($this->value)
            ?? throw ReadError::invalid($this->path, $wanted, Nearest::to($this->value, $names));
    }

    /** A whole number up to `most`. `200.0` is one: JavaScript writes no other. */
    public function number(#[SensitiveParameter] string $wanted, int $most): int
    {
        return self::whole($this->value, $most) ?? $this->wrong($wanted);
    }

    /** `value` where it is a whole number from 0 up to `most`, with or without a point. */
    public static function whole(#[SensitiveParameter] mixed $value, int $most): ?int
    {
        if (\is_int($value)) {
            return $value >= 0 && $value <= $most ? $value : null;
        }
        // A negative zero is none: it is no number of the kind Rust reads.
        $whole = \is_float($value) && !str_starts_with((string) $value, '-') && $value <= $most
            && (float) (int) $value === $value;

        return $whole ? (int) $value : null;
    }

    private function at(string $name, #[SensitiveParameter] mixed $value): self
    {
        return new self($value, $this->path === '' ? $name : "{$this->path}.{$name}");
    }
}

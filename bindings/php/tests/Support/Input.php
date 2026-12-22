<?php

declare(strict_types=1);

namespace Lunarlight\Tests\Support;

use RuntimeException;
use stdClass;

/**
 * What a vector hands an engine, read by name and by type.
 *
 * It remembers what was read of it. A runner that leaves a part of an input alone does not
 * know that part, and would pass a vector it did not answer.
 */
final class Input
{
    /** @var array<string, true> */
    private array $read = [];

    /** @var list<self> */
    private array $within = [];

    /** @param array<string, mixed> $fields */
    private function __construct(private readonly string $path, private readonly array $fields)
    {
    }

    /** @param string $path what it is called when it is not what a runner expects */
    public static function of(string $path, mixed $value): self
    {
        if (!$value instanceof stdClass) {
            throw new RuntimeException("{$path} is not an object");
        }
        $fields = [];
        foreach ((array) $value as $name => $field) {
            $fields[(string) $name] = $field;
        }

        return new self($path, $fields);
    }

    public function has(string $name): bool
    {
        return \array_key_exists($name, $this->fields);
    }

    /**
     * The value as it is, or nothing where there is none, with each {@see Vector::NUL} in a text
     * of it, or of a list at any depth within it, the U+0000 it stands for: a runner that reads a
     * list of pairs, such as headers, hands each over as the vector wrote it. An object within
     * it is read through {@see Input::object} or {@see Input::objects}, which do the same.
     */
    public function any(string $name): mixed
    {
        $this->read[$name] = true;

        return self::restored($this->fields[$name] ?? null);
    }

    public function text(string $name): string
    {
        return $this->maybe($name) ?? throw $this->wrong($name, 'a text');
    }

    public function maybe(string $name): ?string
    {
        $value = $this->any($name);

        return $value === null || \is_string($value) ? $value : throw $this->wrong($name, 'a text');
    }

    public function number(string $name): int
    {
        $value = $this->any($name);

        return \is_int($value) ? $value : throw $this->wrong($name, 'a number');
    }

    /**
     * The number, whole or not: a float where it has a fraction, and where it is a whole number
     * past every int, which {@see Vector::read} keeps as its digits.
     */
    public function real(string $name): int|float
    {
        $value = $this->any($name);
        if (\is_string($value) && preg_match('/\A-?[0-9]+\z/', $value) === 1) {
            return (float) $value;
        }

        return \is_int($value) || \is_float($value) ? $value : throw $this->wrong($name, 'a number');
    }

    /** @return list<string> the texts, or none where the list was left out */
    public function texts(string $name): array
    {
        return array_map(
            fn(mixed $text): string => \is_string($text) ? $text : throw $this->wrong($name, 'a list of texts'),
            $this->list($name),
        );
    }

    /** The object, or an empty one where it was left out. */
    public function object(string $name): self
    {
        return $this->within[] = self::of("{$this->path}.{$name}", $this->any($name) ?? new stdClass());
    }

    /** @return list<self> the objects, or none where the list was left out */
    public function objects(string $name): array
    {
        $objects = array_map(
            fn(mixed $object): self => self::of("{$this->path}.{$name}", $object),
            $this->list($name),
        );
        $this->within = [...$this->within, ...$objects];

        return $objects;
    }

    /** @return list<mixed> */
    public function list(string $name): array
    {
        $list = $this->any($name) ?? [];

        return \is_array($list) ? array_values($list) : throw $this->wrong($name, 'a list');
    }

    /** @return list<string> what nothing has read, at any depth */
    public function unread(): array
    {
        $unread = array_map(
            fn(string $name): string => "{$this->path}.{$name}",
            array_keys(array_diff_key($this->fields, $this->read)),
        );
        foreach ($this->within as $within) {
            $unread = [...$unread, ...$within->unread()];
        }

        return $unread;
    }

    /** `value` with each {@see Vector::NUL} in a text of it, or of a list within it, the U+0000 it stands for. */
    private static function restored(mixed $value): mixed
    {
        return match (true) {
            \is_string($value) => str_replace(Vector::NUL, "\0", $value),
            \is_array($value) => array_map(self::restored(...), $value),
            default => $value,
        };
    }

    private function wrong(string $name, string $wanted): RuntimeException
    {
        return new RuntimeException("{$this->path}.{$name} is not {$wanted}");
    }
}

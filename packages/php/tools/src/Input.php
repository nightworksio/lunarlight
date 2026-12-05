<?php

declare(strict_types=1);

namespace Lunarlight\Tools;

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
    private function __construct(private readonly string $path, private readonly array $fields) {}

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

    /** The value as it is, or nothing where there is none. */
    public function any(string $name): mixed
    {
        $this->read[$name] = true;

        return $this->fields[$name] ?? null;
    }

    public function text(string $name): string
    {
        return $this->maybe($name) ?? throw $this->wrong($name, 'a text');
    }

    public function maybe(string $name): ?string
    {
        $value = $this->any($name);

        return $value === null || \is_string($value) ? self::read($value) : throw $this->wrong($name, 'a text');
    }

    public function number(string $name): int
    {
        $value = $this->any($name);

        return \is_int($value) ? $value : throw $this->wrong($name, 'a number');
    }

    /** @return list<string> the texts, or none where the list was left out */
    public function texts(string $name): array
    {
        return array_map(
            fn(mixed $text): string => \is_string($text)
                ? self::read($text)
                : throw $this->wrong($name, 'a list of texts'),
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

    /** @return ($text is null ? null : string) the text with each {@see Vector::NUL} the U+0000 it stands for */
    private static function read(?string $text): ?string
    {
        return $text === null ? null : str_replace(Vector::NUL, "\0", $text);
    }

    private function wrong(string $name, string $wanted): RuntimeException
    {
        return new RuntimeException("{$this->path}.{$name} is not {$wanted}");
    }
}

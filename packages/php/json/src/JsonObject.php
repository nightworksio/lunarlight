<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;

/** An object's members, in the order they are written, each key once. */
final readonly class JsonObject
{
    /** @param array<array-key, mixed> $members by key; PHP keeps a key of digits as an integer */
    public function __construct(#[SensitiveParameter] private array $members) {}

    /**
     * The value of the member `name`, where it has one that is not `null`: a writer that writes
     * `null` means it has no value to give.
     */
    public function member(string $name): mixed
    {
        return $this->members[$name] ?? null;
    }

    /** Whether it has the member `name`, `null` or not. */
    public function has(string $name): bool
    {
        return \array_key_exists($name, $this->members);
    }

    /**
     * Each member, its key and its value, in the order they are written.
     *
     * @return list<array{string, mixed}>
     */
    public function members(): array
    {
        $members = [];
        foreach ($this->members as $name => $value) {
            $members[] = [(string) $name, $value];
        }

        return $members;
    }

    /** @return array{members: int} how many members it has, never what they say */
    public function __debugInfo(): array
    {
        return ['members' => \count($this->members)];
    }
}

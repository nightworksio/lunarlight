<?php

declare(strict_types=1);

namespace Lunarlight\Json;

use SensitiveParameter;
use SensitiveParameterValue;

/**
 * An object's members, in the order they are written, each key once.
 *
 * A dump shows them by their count alone: they are held in a `SensitiveParameterValue`, so neither
 * `var_export`, a cast to an array nor `json_encode` reads them, and an object is not serialised.
 */
final readonly class JsonObject
{
    /** The members by key, out of every dump's reach. */
    private SensitiveParameterValue $members;

    /** @param array<array-key, mixed> $members by key; PHP keeps a key of digits as an integer */
    public function __construct(#[SensitiveParameter] array $members)
    {
        $this->members = new SensitiveParameterValue($members);
    }

    /**
     * The value of the member `name`, where it has one that is not `null`: a writer that writes
     * `null` means it has no value to give.
     */
    public function member(string $name): mixed
    {
        return $this->byKey()[$name] ?? null;
    }

    /** Whether it has the member `name`, `null` or not. */
    public function has(string $name): bool
    {
        return \array_key_exists($name, $this->byKey());
    }

    /**
     * Each member, its key and its value, in the order they are written.
     *
     * @return list<array{string, mixed}>
     */
    public function members(): array
    {
        $members = [];
        foreach ($this->byKey() as $name => $value) {
            $members[] = [(string) $name, $value];
        }

        return $members;
    }

    /** @return array{members: int} how many members it has, never what they say */
    public function __debugInfo(): array
    {
        return ['members' => \count($this->byKey())];
    }

    /** @return array<array-key, mixed> the members by key */
    private function byKey(): array
    {
        /** @var array<array-key, mixed> */
        return $this->members->getValue();
    }
}

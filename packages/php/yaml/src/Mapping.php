<?php

declare(strict_types=1);

namespace Lunarlight\Yaml;

use Countable;
use Lunarlight\Yaml\Internal\Member;
use SensitiveParameter;
use SensitiveParameterValue;

/** The members of a mapping. */
final readonly class Mapping implements Countable
{
    private SensitiveParameterValue $members;

    /**
     * @param array<array-key, Member> $members each by its key, in the order they are written
     *
     * @internal
     */
    public function __construct(#[SensitiveParameter] array $members)
    {
        $this->members = new SensitiveParameterValue($members);
    }

    /** How many members it has. */
    public function count(): int
    {
        return \count($this->stored());
    }

    /**
     * The value of the key `name`. No mapping has a key twice, so there is one at most. The members
     * are held by their keys, so it is found at once, however many keys the mapping has.
     */
    public function get(#[SensitiveParameter] string $name): ?Node
    {
        $member = $this->stored()[$name] ?? null;

        return $member === null ? null : new Node($member->value);
    }

    /**
     * Every member, in the order they are written: its key and its value.
     *
     * @return list<array{Key, Node}>
     */
    public function members(): array
    {
        return array_map(
            static fn(Member $member): array => [new Key($member->name, $member->at), new Node($member->value)],
            array_values($this->stored()),
        );
    }

    /** @return array{members: int} */
    public function __debugInfo(): array
    {
        return ['members' => $this->count()];
    }

    /** @return array<array-key, Member> */
    private function stored(): array
    {
        /** @var array<array-key, Member> */
        return $this->members->getValue();
    }
}

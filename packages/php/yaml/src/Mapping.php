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
     * @param list<Member> $members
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
     * The value of the key `name`. No mapping has a key twice, so there is one at most. It is found
     * by reading the keys in order: a caller that asks a large mapping for many keys walks
     * {@see Mapping::members()} once instead.
     */
    public function get(#[SensitiveParameter] string $name): ?Node
    {
        foreach ($this->stored() as $member) {
            if ($member->name === $name) {
                return new Node($member->value);
            }
        }

        return null;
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
            $this->stored(),
        );
    }

    /** @return array{members: int} */
    public function __debugInfo(): array
    {
        return ['members' => $this->count()];
    }

    /** @return list<Member> */
    private function stored(): array
    {
        /** @var list<Member> */
        return $this->members->getValue();
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\ActivityPub\Internal;

/**
 * An object's members, in the order they are written.
 *
 * @internal
 */
final readonly class JsonObject
{
    /** @param array<array-key, mixed> $members */
    public function __construct(private array $members) {}

    /** The member `key`, or nothing where it is not there. */
    public function get(string $key): mixed
    {
        return $this->members[$key] ?? null;
    }

    /** Whether the member `key` is there, `null` or not. */
    public function has(string $key): bool
    {
        return \array_key_exists($key, $this->members);
    }
}

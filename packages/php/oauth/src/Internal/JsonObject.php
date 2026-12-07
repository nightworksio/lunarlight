<?php

declare(strict_types=1);

namespace Lunarlight\OAuth\Internal;

use SensitiveParameter;

/**
 * An object of JSON: its members by name, each name once.
 *
 * @internal
 */
final readonly class JsonObject
{
    /** @param array<array-key, mixed> $members */
    public function __construct(
        #[SensitiveParameter]
        private array $members,
    ) {}

    /**
     * The value of the member `name`, where it has one that is not `null`: a service that writes
     * `null` means it has no value to give.
     */
    public function member(string $name): mixed
    {
        return $this->members[$name] ?? null;
    }
}

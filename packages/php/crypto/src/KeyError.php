<?php

declare(strict_types=1);

namespace Lunarlight\Crypto;

use InvalidArgumentException;
use SensitiveParameter;

/**
 * A key that could not be read: why, and the name of the secret it was read from, where it has
 * one. It never quotes the key.
 */
final class KeyError extends InvalidArgumentException
{
    /** The reason's name, in `snake_case`, as {@see Reason::kind()} says it. */
    public readonly string $kind;

    public function __construct(
        public readonly Reason $reason,
        /** The name of the secret the key was read from, where it has one. */
        #[SensitiveParameter]
        public readonly ?string $secretName = null,
    ) {
        $this->kind = $reason->kind();
        $key = $secretName === null ? 'the key' : "the key {$secretName}";
        parent::__construct("{$key} cannot be read: {$reason->says()}");
    }

    /** @internal The same error, naming the secret the key was read from. */
    public function named(?string $name): self
    {
        return new self($this->reason, $name);
    }
}

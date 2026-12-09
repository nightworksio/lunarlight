<?php

declare(strict_types=1);

namespace Lunarlight\Secret;

use LogicException;
use SensitiveParameter;

/**
 * What a value made from a secret, such as a key read from one, uses to be shown only as that
 * secret.
 *
 * Printing it, dumping it and encoding it as JSON write the redaction of the secret it holds,
 * which names that secret where it has a name, and it cannot be serialised: a serialised key is
 * its bytes written to wherever the text goes. The secret is held as a {@see Secret}, so
 * `var_export` and a cast to an array, which read past `__debugInfo`, do not write its bytes
 * either. Every class of the packages that holds a key uses it, so a key is shown one way
 * wherever it is held.
 *
 * The class that uses it implements `JsonSerializable` and `Stringable`, sets `secret` in its
 * constructor, and lets the secret out only through a method of its own.
 */
trait HoldsSecret
{
    private readonly Secret $secret;

    /** The name of the secret it was read from, where it has one. */
    public function name(): ?string
    {
        return $this->secret->name;
    }

    /** How it is shown wherever its bytes would be: the redaction of the secret it was read from. */
    public function redacted(): string
    {
        return $this->secret->redacted();
    }

    /** The redaction. */
    public function __toString(): string
    {
        return $this->redacted();
    }

    /** The redaction. */
    public function jsonSerialize(): string
    {
        return $this->redacted();
    }

    /** @return array<string, string> the secret's name, never its bytes */
    public function __debugInfo(): array
    {
        return ['secret' => $this->redacted()];
    }

    /**
     * A serialised key is its bytes written to wherever the text goes, and read back by whatever
     * unserialises it, so there is none.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException(self::class . ' is not serialised: expose its secret where it has to be sent');
    }

    /**
     * Nor is one made from a serialised text, which could hold anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException(self::class . ' is not unserialised: make it from its secret');
    }
}

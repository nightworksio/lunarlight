<?php

declare(strict_types=1);

namespace Lunarlight\Secret;

use JsonSerializable;
use LogicException;
use SensitiveParameter;
use SensitiveParameterValue;
use Stringable;

/**
 * A secret's value, with the name its configuration gives it where it has one.
 *
 * A token that reaches a log is a token that has to be rotated, and it gets there through a dump
 * nobody thought about. So printing a secret, dumping it in any way PHP has and encoding it as
 * JSON all write its redaction, `[REDACTED]`, or `[REDACTED:NAME]` where it has a name, and it
 * cannot be serialised. The value is held in a `SensitiveParameterValue`, so that `var_export`
 * and a cast to an array, which read past `__debugInfo`, do not write it either, and neither does
 * a stack trace that holds the secret as an argument. {@see Secret::expose()} is the only way out.
 */
final readonly class Secret implements JsonSerializable, Stringable
{
    /**
     * What is shown in place of a secret's value.
     *
     * One spelling for the whole of Lunarlight, so a reader of a log, a recorded exchange or an
     * error's detail learns one marker, and a scan for it finds every place a value was taken out.
     */
    public const string REDACTED = '[REDACTED]';

    /**
     * What a named secret is shown opening with, its name and a `]` following. It is
     * {@see Secret::REDACTED} without its closing bracket, so a search for `[REDACTED` finds both.
     */
    private const string NAMED = '[REDACTED:';

    private SensitiveParameterValue $value;

    private function __construct(
        /**
         * What the configuration calls it, or null where it has no name. It is shown wherever
         * the value would be, so it is never a part of the secret itself.
         */
        public ?string $name,
        #[SensitiveParameter]
        string $value,
    ) {
        $this->value = new SensitiveParameterValue($value);
    }

    /** A secret with no name: a key made in this process, or one whose name would say nothing. */
    public static function of(#[SensitiveParameter] string $value): self
    {
        return new self(null, $value);
    }

    /** The secret `name`, whose value is `value`. */
    public static function named(string $name, #[SensitiveParameter] string $value): self
    {
        return new self($name, $value);
    }

    /**
     * The value, for the code that sends it and nothing else.
     *
     * This is the only way out. Whatever is done with what it answers, writing it to a log
     * included, is done by a caller that wrote `expose`.
     */
    public function expose(): string
    {
        /** @var string */
        return $this->value->getValue();
    }

    /** How it is shown wherever a value would be: `[REDACTED:NAME]`, or `[REDACTED]` where it has no name. */
    public function redacted(): string
    {
        return $this->name === null ? self::REDACTED : self::NAMED . "{$this->name}]";
    }

    /**
     * Whether `other` has the same name and the same value. The values are compared in time that
     * does not depend on where they differ, so the time taken says nothing of either.
     */
    public function sameAs(self $other): bool
    {
        return $this->name === $other->name && hash_equals($this->expose(), $other->expose());
    }

    public function __toString(): string
    {
        return $this->redacted();
    }

    public function jsonSerialize(): string
    {
        return $this->redacted();
    }

    /** @return array{name: ?string, value: string} */
    public function __debugInfo(): array
    {
        return ['name' => $this->name, 'value' => $this->redacted()];
    }

    /**
     * A serialised secret is its value written to wherever the text goes, and read back by
     * whatever unserialises it, so there is none.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a secret is not serialised: expose it where it has to be sent');
    }

    /**
     * Nor is one made from a serialised text, which could hold anything at all.
     *
     * @param array<mixed> $data
     */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a secret is not unserialised: make it with Secret::of or Secret::named');
    }
}

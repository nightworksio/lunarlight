<?php

declare(strict_types=1);

namespace Lunarlight\Doctor;

use JsonSerializable;
use SensitiveParameter;
use Stringable;

/**
 * A text made of plain pieces and secret ones, such as a URL with a password in it, kept apart
 * so that the secret ones are never shown: as text it is the plain pieces with each secret's
 * redaction between them.
 */
final readonly class SecretText implements JsonSerializable, Stringable
{
    /** @param list<string|Secret> $segments */
    private function __construct(#[SensitiveParameter] private array $segments) {}

    /** The text with nothing in it, to be added to. */
    public static function empty(): self
    {
        return new self([]);
    }

    /** The text `value` is: plain where it is a text, a secret where it is a secret. */
    public static function of(#[SensitiveParameter] string|Secret|self $value): self
    {
        return $value instanceof self ? $value : new self([$value]);
    }

    /** The text with `text` after it, as plain text. */
    public function then(#[SensitiveParameter] string $text): self
    {
        return new self([...$this->segments, $text]);
    }

    /** The text with `secret` after it. */
    public function thenSecret(Secret $secret): self
    {
        return new self([...$this->segments, $secret]);
    }

    /** @return list<string|Secret> its pieces, a plain one as its text */
    public function segments(): array
    {
        return $this->segments;
    }

    /** The text with each secret in it redacted. */
    public function __toString(): string
    {
        return implode('', array_map(strval(...), $this->segments));
    }

    public function jsonSerialize(): string
    {
        return (string) $this;
    }
}

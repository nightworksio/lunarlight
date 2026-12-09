<?php

declare(strict_types=1);

namespace Lunarlight\Secret;

use JsonSerializable;
use LogicException;
use Lunarlight\Bytes\Lists;
use SensitiveParameter;
use Stringable;

/**
 * A text that may carry secrets, such as a URL or a header value.
 *
 * It is kept as its pieces rather than as one string, so showing it never has to find the secret
 * in it again: `Bot ` stays readable and the token after it is redacted, with nothing guessed.
 * Printing it, dumping it and encoding it as JSON write the plain pieces with each secret's
 * redaction between them, and the text with its values leaves only through
 * {@see SecretText::expose()}.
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

    /** @return list<string|Secret> its pieces, in order, a plain one as its text */
    public function segments(): array
    {
        return $this->segments;
    }

    /** The text with every secret's value, for the code that sends it and nothing else. */
    public function expose(): string
    {
        return implode('', Lists::map(
            static fn(
                #[SensitiveParameter]
                string|Secret $segment,
            ): string => \is_string($segment) ? $segment : $segment->expose(),
            $this->segments,
        ));
    }

    /** The text with every secret redacted. */
    public function redacted(): string
    {
        return implode('', $this->segments);
    }

    public function __toString(): string
    {
        return $this->redacted();
    }

    public function jsonSerialize(): string
    {
        return $this->redacted();
    }

    /** @return array{text: string} */
    public function __debugInfo(): array
    {
        return ['text' => $this->redacted()];
    }

    /**
     * Not serialised, for the reason a {@see Secret} is not: a text that has no secret in it yet
     * is one `thenSecret` away from having one.
     *
     * @return never
     */
    public function __serialize(): array
    {
        throw new LogicException('a text that may hold a secret is not serialised: expose it where it has to be sent');
    }

    /** @param array<mixed> $data */
    public function __unserialize(#[SensitiveParameter] array $data): never
    {
        throw new LogicException('a text that may hold a secret is not unserialised: make it with SecretText::of');
    }
}

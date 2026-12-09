<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat;

use Lunarlight\Bytes\Lists;
use Lunarlight\MessageFormat\Internal\Mistake;
use Lunarlight\Native\MessageFormat\Formatted as NativeFormatted;
use SensitiveParameter;
use Stringable;

/** A message that was written: its text, its parts and what was wrong. */
final readonly class Formatted implements Stringable
{
    /**
     * @param list<string|array<string, mixed>> $parts
     * @param list<array{end: int, kind: string, start: int}> $errors
     */
    private function __construct(
        #[SensitiveParameter]
        private string $text,
        #[SensitiveParameter]
        private array $parts,
        #[SensitiveParameter]
        private array $errors,
        private ?NativeFormatted $native,
    ) {}

    /** @internal */
    public static function fromNative(NativeFormatted $native): self
    {
        return new self('', [], [], $native);
    }

    /**
     * @internal
     *
     * @param list<string|array<string, mixed>> $parts
     * @param list<Mistake> $errors
     */
    public static function written(
        #[SensitiveParameter]
        string $text,
        #[SensitiveParameter]
        array $parts,
        #[SensitiveParameter]
        array $errors,
    ): self {
        $written = Lists::map(static fn(Mistake $error): array => $error->written(), $errors);

        return new self($text, $parts, $written, null);
    }

    /**
     * Its parts. Text is a string, and every other part an array with one of `value`,
     * `isolate`, `fallback`, `open`, `close` and `standalone`, and where there are any its `id`,
     * `direction` and `options`, by name in order.
     *
     * @return list<string|array<string, mixed>>
     */
    public function parts(): array
    {
        if ($this->native === null) {
            return $this->parts;
        }

        return Lists::map(static function (
            #[SensitiveParameter]
            mixed $part,
        ): string|array {
            if (!\is_array($part)) {
                return (string) $part;
            }
            ksort($part, SORT_STRING);

            return $part;
        }, array_values($this->native->parts()));
    }

    /**
     * What was wrong, each its kind and its place.
     *
     * @return list<array{end: int, kind: string, start: int}>
     */
    public function errors(): array
    {
        if ($this->native === null) {
            return $this->errors;
        }

        /** @var list<array{end: int, kind: string, start: int}> */
        return Message::sorted($this->native->errors());
    }

    /** Its text: all its parts together. A markup is no text, and a value there is none of is its source in braces. */
    public function __toString(): string
    {
        return $this->native !== null ? (string) $this->native : $this->text;
    }
}

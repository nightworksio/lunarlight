<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use Closure;
use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * Reading a text from its first character to its last.
 *
 * @internal
 */
final class Reader
{
    /** Where the next character is. */
    public int $at = 0;

    /** @var list<Mistake> */
    public array $errors = [];

    public readonly int $length;

    public function __construct(#[SensitiveParameter] public readonly string $text)
    {
        $this->length = \strlen($text);
    }

    /**
     * The next character, or nothing at the end.
     *
     * @phpstan-impure
     */
    public function peek(): ?int
    {
        return $this->at < $this->length ? Chars::point($this->text, $this->at) : null;
    }

    /**
     * Passes over the next character, and answers it.
     *
     * @phpstan-impure
     */
    public function next(): ?int
    {
        $next = $this->peek();
        if ($next !== null) {
            $this->at += Chars::width($this->text[$this->at]);
        }

        return $next;
    }

    /**
     * Whether `wanted` is next.
     *
     * @phpstan-impure
     */
    public function sees(#[SensitiveParameter] string $wanted): bool
    {
        return substr_compare($this->text, $wanted, $this->at, \strlen($wanted)) === 0;
    }

    /**
     * Passes over `wanted` when it is next.
     *
     * @phpstan-impure
     */
    public function eat(#[SensitiveParameter] string $wanted): bool
    {
        if (!$this->sees($wanted)) {
            return false;
        }
        $this->at += \strlen($wanted);

        return true;
    }

    /**
     * The characters that are next for as long as they are `wanted`.
     *
     * @param Closure(int): bool $wanted
     *
     * @phpstan-impure
     */
    public function take(Closure $wanted): string
    {
        $start = $this->at;
        while ($this->at < $this->length && $wanted(Chars::point($this->text, $this->at))) {
            $this->at += Chars::width($this->text[$this->at]);
        }

        return substr($this->text, $start, $this->at - $start);
    }

    /**
     * Goes on reading at the next of `marks`, or at the end.
     *
     * @param list<string> $marks
     */
    public function resume(#[SensitiveParameter] array $marks): void
    {
        while (!Lists::any($marks, $this->sees(...)) && $this->next() !== null) {
            // Each character is passed over until a mark is next.
        }
    }

    /**
     * Adds an error, unless it is the last one again: a message that ends too soon ends too soon
     * for all that was open.
     */
    public function fail(Mistake $error): void
    {
        if ($this->errors === [] || !$this->errors[\count($this->errors) - 1]->same($error)) {
            $this->errors[] = $error;
        }
    }

    /** The error that something else should be next. */
    public function expected(#[SensitiveParameter] string $expected): Mistake
    {
        $width = $this->at < $this->length ? Chars::width($this->text[$this->at]) : 0;

        return Mistake::syntax($expected, $this->at, $this->at + $width);
    }

    /**
     * Passes over `wanted`, which must be next.
     *
     * @throws Mistake
     */
    public function need(#[SensitiveParameter] string $wanted, #[SensitiveParameter] string $expected): void
    {
        if (!$this->eat($wanted)) {
            throw $this->expected($expected);
        }
    }
}

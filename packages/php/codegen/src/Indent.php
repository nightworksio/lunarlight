<?php

declare(strict_types=1);

namespace Lunarlight\Codegen;

use ValueError;

/** What one level of indentation is: a number of spaces, from 0 to 255 as in Rust, or one tab. */
final readonly class Indent
{
    private function __construct(
        /** The spaces of a level, or null for a tab. */
        public ?int $spaces,
    ) {}

    /** @throws ValueError where `spaces` is not from 0 to 255 */
    public static function spaces(int $spaces): self
    {
        if ($spaces < 0 || $spaces > 255) {
            throw new ValueError("an indent is 0 to 255 spaces, not {$spaces}");
        }

        return new self($spaces);
    }

    public static function tab(): self
    {
        return new self(null);
    }

    /** One level of it. */
    public function level(): string
    {
        return $this->spaces === null ? "\t" : str_repeat(' ', $this->spaces);
    }
}

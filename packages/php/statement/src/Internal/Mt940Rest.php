<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Closure;
use SensitiveParameter;

/**
 * What is left of a statement line, a character at a time.
 *
 * @internal
 */
final class Mt940Rest
{
    /** @var list<string> */
    private readonly array $glyphs;

    private int $at = 0;

    public function __construct(#[SensitiveParameter] string $text)
    {
        $this->glyphs = Text::characters($text);
    }

    /**
     * Exactly `count` characters that are each `wanted`, taken off, or nothing taken.
     *
     * @param Closure(string): bool $wanted
     */
    public function exactly(int $count, Closure $wanted): ?string
    {
        $glyphs = \array_slice($this->glyphs, $this->at, $count);
        if (\count($glyphs) !== $count || !array_all($glyphs, $wanted)) {
            return null;
        }
        $this->at += $count;

        return implode('', $glyphs);
    }

    /**
     * Up to `most` characters that are each `wanted`, taken off.
     *
     * @param Closure(string): bool $wanted
     */
    public function upTo(int $most, Closure $wanted): string
    {
        $taken = '';
        for (
            $count = 0;
            $count < $most && isset($this->glyphs[$this->at]) && $wanted($this->glyphs[$this->at]);
            ++$count
        ) {
            $taken .= $this->glyphs[$this->at];
            ++$this->at;
        }

        return $taken;
    }

    /** Whether the line goes on with `literal`, which is ASCII and is then taken off. */
    public function skip(#[SensitiveParameter] string $literal): bool
    {
        $length = \strlen($literal);
        if (implode('', \array_slice($this->glyphs, $this->at, $length)) !== $literal) {
            return false;
        }
        $this->at += $length;

        return true;
    }

    /** Whether nothing is left. */
    public function done(): bool
    {
        return $this->at >= \count($this->glyphs);
    }
}

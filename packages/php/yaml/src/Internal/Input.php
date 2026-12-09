<?php

declare(strict_types=1);

namespace Lunarlight\Yaml\Internal;

use SensitiveParameter;

/**
 * The characters of a text, each one of UTF-8, as the parser reads a `&str`. Past the end, a
 * character reads as NUL.
 *
 * @internal
 */
final class Input
{
    private int $at = 0;

    private readonly int $count;

    /** @param list<string> $chars */
    public function __construct(#[SensitiveParameter] private readonly array $chars)
    {
        $this->count = \count($chars);
    }

    public function peek(): string
    {
        return $this->chars[$this->at] ?? "\0";
    }

    public function peekNth(int $n): string
    {
        return $this->chars[$this->at + $n] ?? "\0";
    }

    /** The next character, or nothing at the end: unlike {@see Input::peek()}, NUL is not the end. */
    public function peekOpt(): ?string
    {
        return $this->chars[$this->at] ?? null;
    }

    public function skip(): void
    {
        $this->at = min($this->at + 1, $this->count);
    }

    public function skipN(int $count): void
    {
        $this->at = min($this->at + $count, $this->count);
    }

    public function next2Are(#[SensitiveParameter] string $one, #[SensitiveParameter] string $two): bool
    {
        return ($this->chars[$this->at] ?? null) === $one && ($this->chars[$this->at + 1] ?? null) === $two;
    }

    private function next3Are(#[SensitiveParameter] string $one): bool
    {
        return ($this->chars[$this->at] ?? null) === $one
            && ($this->chars[$this->at + 1] ?? null) === $one
            && ($this->chars[$this->at + 2] ?? null) === $one;
    }

    private function endsIndicator(): bool
    {
        $fourth = $this->chars[$this->at + 3] ?? null;

        return $fourth === null || Characters::isBlankOrBreakz($fourth);
    }

    public function nextIsDocumentIndicator(): bool
    {
        return ($this->next3Are('.') || $this->next3Are('-')) && $this->endsIndicator();
    }

    public function nextIsDocumentStart(): bool
    {
        return $this->next3Are('-') && $this->endsIndicator();
    }

    public function nextIsDocumentEnd(): bool
    {
        return $this->next3Are('.') && $this->endsIndicator();
    }

    /**
     * Skips spaces, and tabs where `tabs` says, and a comment after them, up to the end of the
     * line. The count is of what it skipped, and the refusal is of a comment with nothing before it
     * to separate it from a token.
     *
     * @return array{int, array{tabs: bool, spaces: bool}|string}
     */
    public function skipWsToEol(bool $tabs): array
    {
        $spaces = false;
        $tabbed = false;
        $start = $this->at;
        for (;;) {
            $c = $this->peek();
            if ($c === ' ') {
                $spaces = true;
            } elseif ($c === "\t" && $tabs) {
                $tabbed = true;
            } else {
                break;
            }
            ++$this->at;
        }
        $consumed = $this->at - $start;
        if ($this->peekOpt() === '#') {
            if (!$tabbed && !$spaces) {
                return [$consumed, 'comments must be separated from other tokens by whitespace'];
            }
            $consumed += $this->skipWhileNonBreakz();
        }

        return [$consumed, ['tabs' => $tabbed, 'spaces' => $spaces]];
    }

    public function nextCanBePlainScalar(bool $inFlow): bool
    {
        $nc = $this->peekNth(1);
        $c = $this->peek();
        if ($c === ':' && (Characters::isBlankOrBreakz($nc) || ($inFlow && Characters::isFlow($nc)))) {
            return false;
        }

        return $c !== Characters::BOM && !($inFlow && Characters::isFlow($c));
    }

    public function nextIsBlankOrBreak(): bool
    {
        $c = $this->peek();

        return Characters::isBlank($c) || Characters::isBreak($c);
    }

    public function nextIsBlankOrBreakz(): bool
    {
        return Characters::isBlankOrBreakz($this->peek());
    }

    public function nextIsBlank(): bool
    {
        return Characters::isBlank($this->peek());
    }

    public function nextIsBreak(): bool
    {
        return Characters::isBreak($this->peek());
    }

    public function nextIsBreakz(): bool
    {
        return Characters::isBreakz($this->peek());
    }

    public function nextIsZ(): bool
    {
        return Characters::isZ($this->peek());
    }

    public function nextIsFlow(): bool
    {
        return Characters::isFlow($this->peek());
    }

    public function nextIsDigit(): bool
    {
        return Characters::isDigit($this->peek());
    }

    public function skipWhileNonBreakz(): int
    {
        $count = 0;
        while (Characters::isYamlNonBreak($this->peek())) {
            ++$count;
            ++$this->at;
        }

        return $count;
    }

    public function skipWhileBlank(): int
    {
        $count = 0;
        while (Characters::isBlank($this->peek())) {
            ++$count;
            ++$this->at;
        }

        return $count;
    }

    /**
     * Takes the letters that follow; the count is of their bytes, which are as many.
     *
     * @return array{string, int}
     */
    public function fetchWhileIsAlpha(): array
    {
        $taken = '';
        while (Characters::isAlpha($this->peek())) {
            $taken .= $this->peek();
            ++$this->at;
        }

        return [$taken, \strlen($taken)];
    }

    /**
     * Takes what follows up to a space or a line end, and counts its characters. The Rust crate's
     * parser counts these in bytes, in a directive's name and its words, and the crate maps its
     * places back to characters, so every place here is counted in characters alike.
     *
     * @return array{string, int}
     */
    public function fetchWhileIsYamlNonSpace(): array
    {
        $taken = '';
        $count = 0;
        while (Characters::isYamlNonSpace($this->peek())) {
            $taken .= $this->peek();
            ++$count;
            ++$this->at;
        }

        return [$taken, $count];
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * Reads the expression of a `Plural-Forms` header, from its first byte to its last.
 *
 * @internal
 */
final class FormsParser
{
    /** Where the next byte is. */
    private int $at = 0;

    /** How many nodes were read. */
    private int $nodes = 0;

    /** How many parentheses, `!` and `?` are open. */
    private int $open = 0;

    /** @param int $base where `text` is in what the caller gave, so that a place is in that */
    private function __construct(#[SensitiveParameter] private readonly string $text, private readonly int $base) {}

    /**
     * Reads all of `text`, which begins at `base` in what the caller gave.
     *
     * @throws FormsMistake
     */
    public static function read(#[SensitiveParameter] string $text, int $base): FormsNode
    {
        $parser = new self($text, $base);
        $node = $parser->choice();
        $parser->blank();
        if ($parser->at < \strlen($text)) {
            throw $parser->expected('an operator');
        }

        return $node;
    }

    /** Passes over space and tab, the blanks gettext passes over. */
    private function blank(): void
    {
        $this->at += strspn($this->text, " \t", $this->at);
    }

    /** Passes over `wanted` when it is next. */
    private function eat(#[SensitiveParameter] string $wanted): bool
    {
        if (($this->text[$this->at] ?? '') !== $wanted) {
            return false;
        }
        ++$this->at;

        return true;
    }

    private function error(string $kind, int $start, int $end): FormsMistake
    {
        return new FormsMistake($kind, $this->base + $start, $this->base + $end);
    }

    /** The error that something else should be next: at its next character, or at the end. */
    private function expected(#[SensitiveParameter] string $expected): FormsMistake
    {
        $width = $this->at < \strlen($this->text) ? Chars::width($this->text[$this->at]) : 0;

        return new FormsMistake('syntax_error', $this->base + $this->at, $this->base + $this->at + $width, $expected);
    }

    /**
     * Counts the node from `at` to where reading is.
     *
     * @throws FormsMistake
     */
    private function count(int $at): void
    {
        if (++$this->nodes > Forms::MOST_NODES) {
            throw $this->error('too_many', $at, $this->at);
        }
    }

    /**
     * Opens the `(`, `!` or `?` at `at`.
     *
     * @throws FormsMistake
     */
    private function enter(int $at): void
    {
        if (++$this->open > Forms::MOST_DEPTH) {
            throw $this->error('too_deep', $at, $at + 1);
        }
    }

    /**
     * `a ? b : c`, or what binds more tightly. A `?` is open until its last branch is read.
     *
     * @throws FormsMistake
     */
    private function choice(): FormsNode
    {
        $condition = $this->binary(1);
        $this->blank();
        $at = $this->at;
        if (!$this->eat('?')) {
            return $condition;
        }
        $this->count($at);
        $this->enter($at);
        $then = $this->choice();
        $this->blank();
        if (!$this->eat(':')) {
            throw $this->expected('`:`');
        }
        $otherwise = $this->choice();
        --$this->open;

        return new FormsNode('?', operands: [$condition, $then, $otherwise]);
    }

    /**
     * The operators of `level` and those that bind more tightly, grouped from the left.
     *
     * @throws FormsMistake
     */
    private function binary(int $level): FormsNode
    {
        $left = $this->unary();
        while (true) {
            $this->blank();
            $found = null;
            foreach (FormsNode::OPERATORS as $written => $binds) {
                if ($binds >= $level && substr_compare($this->text, $written, $this->at, \strlen($written)) === 0) {
                    $found = $written;
                    break;
                }
            }
            if ($found === null) {
                return $left;
            }
            $at = $this->at;
            $this->at += \strlen($found);
            $this->count($at);
            $right = $this->binary(FormsNode::OPERATORS[$found] + 1);
            $left = new FormsNode($found, operands: [$left, $right]);
        }
    }

    /**
     * `!a`, `(a)`, `n` or a number. A `!` is open until its operand is read, and a `(` until
     * its `)`.
     *
     * @throws FormsMistake
     */
    private function unary(): FormsNode
    {
        $this->blank();
        $at = $this->at;
        if (($this->text[$at] ?? '') === '!' && ($this->text[$at + 1] ?? '') !== '=') {
            ++$this->at;
            $this->count($at);
            $this->enter($at);
            $inner = $this->unary();
            --$this->open;

            return new FormsNode('!', operands: [$inner]);
        }
        if ($this->eat('(')) {
            $this->enter($at);
            $inner = $this->choice();
            $this->blank();
            if (!$this->eat(')')) {
                throw $this->expected('`)`');
            }
            --$this->open;

            return $inner;
        }
        if ($this->eat('n')) {
            $this->count($at);

            return new FormsNode('n');
        }
        $digits = strspn($this->text, '0123456789', $at);
        if ($digits === 0) {
            throw $this->expected('an operand');
        }
        $this->at += $digits;
        $this->count($at);
        $number = U64::read(substr($this->text, $at, $digits));
        if ($number === null) {
            throw $this->error('too_large', $at, $this->at);
        }

        return new FormsNode('number', $number);
    }
}

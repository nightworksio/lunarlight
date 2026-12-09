<?php

declare(strict_types=1);

namespace Lunarlight\MessageFormat\Internal;

use SensitiveParameter;

/**
 * An expression of the count `n` in a `Plural-Forms` header: `n`, a number, `!a`, `a op b` or
 * `a ? b : c`.
 *
 * @internal
 */
final readonly class FormsNode
{
    /** How tightly a choice binds: the loosest of all. */
    public const int CHOICE = 0;

    /** How tightly `!` binds, tighter than every operator between two operands. */
    public const int NOT = 7;

    /** How tightly `n` and a number bind: nothing comes apart from them. */
    public const int LEAF = 8;

    /**
     * The operators between two operands, as they are written, each with how tightly it binds,
     * from 1 for `||` to 6 for `*`. One that begins another, such as `<` of `<=`, comes after
     * it, so that the longer one is found first.
     */
    public const array OPERATORS = [
        '||' => 1, '&&' => 2, '==' => 3, '!=' => 3, '<=' => 4, '>=' => 4, '<' => 4, '>' => 4,
        '+' => 5, '-' => 5, '*' => 6, '/' => 6, '%' => 6,
    ];

    /**
     * @param string $kind `n`, `number`, `!`, `?` or the operator
     * @param int $number the number, as the 64 bits of an integer
     * @param list<self> $operands
     */
    public function __construct(
        public string $kind,
        public int $number = /* @infection-ignore-all equivalent: only a number's number is read */ 0,
        #[SensitiveParameter]
        public array $operands = [],
    ) {}

    /** How tightly it binds, which says where it needs parentheses. */
    public function level(): int
    {
        return match ($this->kind) {
            'n', 'number' => self::LEAF,
            '!' => self::NOT,
            '?' => self::CHOICE,
            default => self::OPERATORS[$this->kind],
        };
    }

    /**
     * Its value for the count `n`, `depth` nodes deep at most.
     *
     * The order is gettext's: the left operand first, the right one only where `||` and `&&`
     * need it, and only the branch of a choice that is taken. So `n == 0 || 1 / n` divides by
     * nothing, and a node deeper than `depth` fails only where it is reached.
     *
     * @return int|string the value, or why it has none: `division_by_zero` or `too_deep`
     */
    public function value(int $n, int $depth): int|string
    {
        if ($depth === 0) {
            return 'too_deep';
        }
        --$depth;
        if ($this->kind === 'n') {
            return $n;
        }
        if ($this->kind === 'number') {
            return $this->number;
        }
        $first = $this->operands[0]->value($n, $depth);
        if (\is_string($first)) {
            return $first;
        }
        if ($this->kind === '!') {
            return $first === 0 ? 1 : 0;
        }
        if ($this->kind === '?') {
            return $this->operands[$first === 0 ? 2 : 1]->value($n, $depth);
        }
        if ($this->kind === '||' && $first !== 0) {
            return 1;
        }
        if ($this->kind === '&&' && $first === 0) {
            return 0;
        }
        $second = $this->operands[1]->value($n, $depth);

        return \is_string($second) ? $second : self::apply($this->kind, $first, $second);
    }

    /**
     * Its value for two values. A truth is 1 and a falsehood 0.
     *
     * @return int|string the value, or `division_by_zero`
     */
    private static function apply(#[SensitiveParameter] string $operator, int $left, int $right): int|string
    {
        $compared = U64::compare($left, $right);

        return match ($operator) {
            '||' => (int) ($left !== 0 || $right !== 0),
            '&&' => (int) ($left !== 0 && $right !== 0),
            '==' => (int) ($left === $right),
            '!=' => (int) ($left !== $right),
            '<' => (int) ($compared < 0),
            '>' => (int) ($compared > 0),
            '<=' => (int) ($compared <= 0),
            '>=' => (int) ($compared >= 0),
            '+' => U64::add($left, $right),
            '-' => U64::subtract($left, $right),
            '*' => U64::multiply($left, $right),
            '/' => $right === 0 ? 'division_by_zero' : U64::divide($left, $right),
            default => $right === 0 ? 'division_by_zero' : U64::remainder($left, $right),
        };
    }

    /** Writes it, with a parenthesis only where C needs one. */
    public function __toString(): string
    {
        return match ($this->kind) {
            'n' => 'n',
            'number' => U64::write($this->number),
            '!' => '!' . $this->operands[0]->within($this->operands[0]->level() < self::NOT),
            '?' => $this->operands[0]->within($this->operands[0]->level() === self::CHOICE)
                . " ? {$this->operands[1]} : {$this->operands[2]}",
            default => $this->operands[0]->within($this->operands[0]->level() < $this->level())
                . " {$this->kind} " . $this->operands[1]->within($this->operands[1]->level() <= $this->level()),
        };
    }

    private function within(bool $parenthesised): string
    {
        return $parenthesised ? "({$this})" : (string) $this;
    }
}

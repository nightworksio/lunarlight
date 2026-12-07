<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use SensitiveParameter;

/**
 * An expression compiled to an automaton, and whether a path matches it anywhere.
 *
 * A path is walked once, keeping every place in the automaton the path so far can have reached,
 * so matching never backtracks and takes time in proportion to the path's length times the
 * automaton's size, whatever the expression holds. Its size is counted as
 * {@see Program::BYTES} for each of its instructions: the measure the compiled limits are in.
 *
 * @internal
 */
final class Program
{
    /** What one instruction counts as, in bytes, against the compiled limits. */
    public const int BYTES = 16;

    /** The start of the path. */
    public const int START = 0;

    /** The end of the path. */
    public const int END = 1;

    /** The start of the path or the place after a `\n`. */
    public const int LINE_START = 2;

    /** The end of the path or the place before a `\n`. */
    public const int LINE_END = 3;

    /** A place between an ASCII word character and anything else. */
    public const int WORD = 4;

    /** A place that is no ASCII word boundary. */
    public const int NOT_WORD = 5;

    /** The expression matches. */
    private const int MATCH = 0;

    /** One character its test takes, then the next instruction. */
    private const int STEP = 1;

    /** Either of two instructions. */
    private const int SPLIT = 2;

    /** Where its look holds, the next instruction. */
    private const int LOOK = 3;

    /** @var list<array{int, int, int}> each an operation and what it names */
    private array $instructions = [[self::MATCH, 0, 0]];

    /** @var list<Test> the tests its steps name */
    private array $tests = [];

    private int $start = 0;

    /** Whether it matches only from the start of a path, so that it is not tried from anywhere else. */
    private bool $anchored = false;

    private function __construct(private readonly int $most) {}

    /**
     * `root` compiled, or null where it compiles to more than `most` bytes. No more than that is
     * ever built.
     */
    public static function compile(Node $root, int $most): ?self
    {
        $program = new self(intdiv(max($most, 0), self::BYTES));
        try {
            $program->start = $program->emitted($root, 0);
        } catch (TooBig) {
            return null;
        }
        $program->anchored = $program->onlyAtTheStart();

        return $program;
    }

    /** How many bytes it counts as. */
    public function bytes(): int
    {
        return \count($this->instructions) * self::BYTES;
    }

    /**
     * Whether the expression matches anywhere in the path of `points`.
     *
     * @param list<int> $points the path's characters, as code points
     */
    public function matches(#[SensitiveParameter] array $points): bool
    {
        $current = [];
        $seen = [];
        if ($this->follow($current, $seen, $this->start, 0, $points)) {
            return true;
        }
        foreach ($points as $at => $point) {
            $next = [];
            $seen = [];
            foreach (array_keys($current) as $pc) {
                [, $test, $after] = $this->instructions[$pc];
                if ($this->tests[$test]->takes($point) && $this->follow($next, $seen, $after, $at + 1, $points)) {
                    return true;
                }
            }
            if (!$this->anchored && $this->follow($next, $seen, $this->start, $at + 1, $points)) {
                return true;
            }
            if ($next === [] && $this->anchored) {
                // No way is left open, and none opens later.
                return false;
            }
            $current = $next;
        }

        return false;
    }

    /**
     * Adds to `steps` each step reached from `pc` at `at` of the path without taking a
     * character, and answers whether the expression matches there.
     *
     * @param array<int, true> $steps
     * @param array<int, true> $seen
     * @param list<int> $points
     */
    private function follow(
        #[SensitiveParameter]
        array &$steps,
        #[SensitiveParameter]
        array &$seen,
        int $pc,
        int $at,
        #[SensitiveParameter]
        array $points,
    ): bool {
        $pending = [$pc];
        while ($pending !== []) {
            $pc = array_pop($pending);
            if (isset($seen[$pc])) {
                continue;
            }
            $seen[$pc] = true;
            [$operation, $first, $second] = $this->instructions[$pc];
            if ($operation === self::MATCH) {
                return true;
            }
            if ($operation === self::STEP) {
                $steps[$pc] = true;
            } elseif ($operation === self::SPLIT) {
                array_push($pending, $second, $first);
            } elseif (self::holds($first, $at, $points)) {
                $pending[] = $second;
            }
        }

        return false;
    }

    /**
     * Whether `look` holds at `at` of the path of `points`, the place before the character of
     * that index.
     *
     * @param list<int> $points
     */
    private static function holds(int $look, int $at, #[SensitiveParameter] array $points): bool
    {
        $before = $points[$at - 1] ?? null;
        $after = $points[$at] ?? null;

        return match ($look) {
            self::START => $before === null,
            self::END => $after === null,
            self::LINE_START => $before === null || $before === 0x0A,
            self::LINE_END => $after === null || $after === 0x0A,
            self::WORD => self::word($before) !== self::word($after),
            default => self::word($before) === self::word($after),
        };
    }

    /** Whether `point` is an ASCII word character, as Rust's ASCII word boundary reads one. */
    private static function word(?int $point): bool
    {
        return $point !== null && ($point === 0x5F || ($point >= 0x30 && $point <= 0x39)
            || ($point >= 0x41 && $point <= 0x5A) || ($point >= 0x61 && $point <= 0x7A));
    }

    /**
     * Whether every way from the start reaches a step or the end only past the start of the
     * path, so that the expression can match from there alone.
     */
    private function onlyAtTheStart(): bool
    {
        $pending = [$this->start];
        $seen = [];
        while ($pending !== []) {
            $pc = array_pop($pending);
            if (isset($seen[$pc])) {
                continue;
            }
            $seen[$pc] = true;
            [$operation, $first, $second] = $this->instructions[$pc];
            if ($operation === self::MATCH || $operation === self::STEP) {
                return false;
            }
            if ($operation === self::SPLIT) {
                array_push($pending, $first, $second);
            } elseif ($first !== self::START) {
                $pending[] = $second;
            }
        }

        return true;
    }

    /**
     * The instruction `node` starts at, compiled to go on to `next`.
     *
     * @throws TooBig
     */
    private function emitted(Node $node, int $next): int
    {
        switch ($node->kind) {
            case Node::STEP:
                $this->tests[] = $node->test ?? Test::any(true);

                return $this->emit(self::STEP, \count($this->tests) - 1, $next);

            case Node::LOOK:
                return $this->emit(self::LOOK, $node->look, $next);

            case Node::GROUP:
                return $this->emitted($node->children[0], $next);

            case Node::CONCAT:
                foreach (array_reverse($node->children) as $child) {
                    $next = $this->emitted($child, $next);
                }

                return $next;

            case Node::ALTERNATION:
                $entries = array_map(fn(Node $child): int => $this->emitted($child, $next), $node->children);
                $entry = array_pop($entries) ?? $next;
                foreach (array_reverse($entries) as $first) {
                    $entry = $this->emit(self::SPLIT, $first, $entry);
                }

                return $entry;

            case Node::REPEAT:
                return $this->repeated($node, $next);

            default:
                return $next;
        }
    }

    /**
     * The instruction a repetition starts at: its least copies, then a loop where it has no most,
     * or else each further copy optional.
     *
     * @throws TooBig
     */
    private function repeated(Node $node, int $next): int
    {
        $child = $node->children[0];
        if ($node->most === null) {
            $tail = $this->emit(self::SPLIT, 0, $next);
            $this->instructions[$tail][1] = $this->emitted($child, $tail);
        } else {
            $tail = $next;
            for ($copy = $node->least; $copy < $node->most; ++$copy) {
                $tail = $this->emit(self::SPLIT, $this->emitted($child, $tail), $next);
            }
        }
        for ($copy = 0; $copy < $node->least; ++$copy) {
            $tail = $this->emitted($child, $tail);
        }

        return $tail;
    }

    /**
     * Adds an instruction, and answers where it is.
     *
     * @throws TooBig where it would hold more instructions than its limit
     */
    private function emit(int $operation, int $first, int $second): int
    {
        if (\count($this->instructions) >= $this->most) {
            throw new TooBig();
        }
        $this->instructions[] = [$operation, $first, $second];

        return \count($this->instructions) - 1;
    }
}

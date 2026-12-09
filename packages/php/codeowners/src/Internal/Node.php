<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * A part of an expression, shaped as the Rust `regex` crate parses the expression a Go one is
 * written as, so that it nests as deep as Rust counts it.
 *
 * @internal
 */
final readonly class Node
{
    /** One character that its test takes. */
    public const int STEP = 1;

    /** A place that its look holds at: an anchor or a word boundary. */
    public const int LOOK = 2;

    /** Flags set alone, which Rust keeps as a part of its own that matches nothing. */
    public const int FLAGS = 3;

    /** A group, around its one child. */
    public const int GROUP = 4;

    /** Its one child, repeated from its least to its most times. */
    public const int REPEAT = 5;

    /** Its children, one after the other: none, or two or more. */
    public const int CONCAT = 6;

    /** Any one of its children: two or more. */
    public const int ALTERNATION = 7;

    /**
     * @param list<Node> $children
     * @param int $holds for a step or a look, how deep it nests on its own; for a look, which look
     */
    private function __construct(
        public int $kind,
        #[SensitiveParameter]
        public array $children = [],
        public ?Test $test = null,
        public int $look = /* @infection-ignore-all equivalent: only a look's look is read */ 0,
        public int $least = /* @infection-ignore-all equivalent: only a repetition's least is read */ 0,
        public ?int $most = null,
        private int $holds = 0,
    ) {}

    public static function flags(): self
    {
        return new self(self::FLAGS);
    }

    /** A character `test` takes, which Rust writes nested `depth` deep. */
    public static function step(Test $test, int $depth = 0): self
    {
        return new self(self::STEP, test: $test, holds: $depth);
    }

    /** The place `look` names, one of {@see Program}'s looks, which Rust writes nested `depth` deep. */
    public static function look(int $look, int $depth = 0): self
    {
        return new self(self::LOOK, look: $look, holds: $depth);
    }

    public static function group(self $child): self
    {
        return new self(self::GROUP, [$child]);
    }

    /** `child` repeated at least `least` times and at most `most`, or any number where it is null. */
    public static function repeat(self $child, int $least, ?int $most): self
    {
        return new self(self::REPEAT, [$child], least: $least, most: $most);
    }

    /**
     * The branches of an alternation, each its parts one after the other, as Rust shapes them:
     * one part alone is itself, and one branch alone is itself.
     *
     * @param non-empty-list<list<self>> $branches
     */
    public static function alternation(#[SensitiveParameter] array $branches): self
    {
        $branches = Lists::map(self::concat(...), $branches);

        return \count($branches) === 1 ? $branches[0] : new self(self::ALTERNATION, $branches);
    }

    /**
     * The parts of a branch, one after the other: one part alone is itself, and none matches
     * nothing but the empty text, an empty group or branch.
     *
     * @param list<self> $parts
     */
    private static function concat(#[SensitiveParameter] array $parts): self
    {
        return \count($parts) === 1 ? $parts[0] : new self(self::CONCAT, $parts);
    }

    /**
     * How deep it nests as Rust counts it: a group, a repetition, a class, a run of two parts or
     * more and an alternation each one deeper than what it holds.
     */
    public function depth(): int
    {
        if ($this->children === []) {
            return $this->holds;
        }

        return 1 + max(array_map(static fn(self $child): int => $child->depth(), $this->children));
    }
}

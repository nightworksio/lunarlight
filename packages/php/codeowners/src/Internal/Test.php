<?php

declare(strict_types=1);

namespace Lunarlight\Codeowners\Internal;

use SensitiveParameter;

/**
 * What one character of a path is asked by one step of an expression: a character, a class, or
 * any character, as the Rust `regex` crate reads the expression a Go one is written as.
 *
 * Where case is ignored, a character is taken where any character of its orbit
 * ({@see Folding}) is a member; a nested class is folded before it is negated, and so is the
 * whole, as Rust folds and negates them.
 *
 * @internal
 */
final readonly class Test
{
    /** Any character at all. */
    private const int ANY = 0;

    /** Any character but `\n`. */
    private const int LINE = 1;

    /** The members of a class. */
    private const int MEMBERS = 2;

    /**
     * @param list<array{int, int}> $ranges its members, each a lowest and a highest code point
     * @param list<array{bool, list<array{int, int}>}> $nested the classes among its members,
     *                                                         each negated or not
     */
    private function __construct(
        private int $kind,
        private bool $negated = false,
        #[SensitiveParameter]
        private array $ranges = [],
        #[SensitiveParameter]
        private array $nested = [],
        private bool $folded = false,
    ) {}

    /** The character `point`, of any case where `folded`. */
    public static function character(int $point, bool $folded): self
    {
        return new self(self::MEMBERS, ranges: [[$point, $point]], folded: $folded);
    }

    /** Any character, or with `newlines` false any but `\n`. */
    public static function any(bool $newlines): self
    {
        return new self($newlines ? self::ANY : self::LINE);
    }

    /**
     * A class of `ranges` and `nested` classes, negated or not, of any case where `folded`.
     *
     * @param list<array{int, int}> $ranges
     * @param list<array{bool, list<array{int, int}>}> $nested
     */
    public static function members(
        bool $negated,
        #[SensitiveParameter]
        array $ranges,
        #[SensitiveParameter]
        array $nested,
        bool $folded,
    ): self {
        return new self(self::MEMBERS, $negated, $ranges, $nested, $folded);
    }

    /** Whether it takes the character `point`. */
    public function takes(int $point): bool
    {
        if ($this->kind !== self::MEMBERS) {
            return $this->kind === self::ANY || $point !== 0x0A;
        }
        $points = $this->folded ? Folding::orbit($point) : [$point];
        $member = self::among($points, $this->ranges)
            || array_any($this->nested, static fn(array $class): bool => self::among($points, $class[1]) !== $class[0]);

        return $member !== $this->negated;
    }

    /**
     * Whether any of `points` is in one of `ranges`.
     *
     * @param list<int> $points
     * @param list<array{int, int}> $ranges
     */
    private static function among(#[SensitiveParameter] array $points, #[SensitiveParameter] array $ranges): bool
    {
        foreach ($points as $point) {
            foreach ($ranges as [$low, $high]) {
                if ($low <= $point && $point <= $high) {
                    return true;
                }
            }
        }

        return false;
    }
}

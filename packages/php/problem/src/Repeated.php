<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

use SensitiveParameter;

/**
 * One problem, with how many times it happened.
 *
 * Twenty requests failing for one reason is one thing wrong, and a screen listing it twenty
 * times reads as twenty: harder to act on, and frightening in a way the situation does not
 * warrant. So identical problems are folded into one, and the count is kept rather than
 * discarded: "this happened twelve times" is information, and losing it would be the opposite
 * mistake.
 */
final readonly class Repeated
{
    private function __construct(
        /** The problem, as it was first reported. */
        public Problem $problem,
        /** How many times it happened. Always at least one. */
        public int $times,
    ) {}

    /**
     * `problems` with each that is the same as one before it folded into that one, which keeps
     * its place and counts it.
     *
     * The same is the same code and the same account of what happened. The same code about two
     * different things, two files or two services, is the same *kind* of problem twice, and
     * folding those would report one of them and hide the other. What it means and what to do
     * follow from what happened, and the detail is for whoever runs the service, so neither of
     * them makes two problems different. The first of each is the one kept, as it was reported.
     *
     * @param iterable<Problem> $problems
     *
     * @return list<self>
     */
    public static function folded(#[SensitiveParameter] iterable $problems): array
    {
        $kept = [];
        foreach ($problems as $problem) {
            // A code is the same where everything published about it is.
            $same = serialize([$problem->code, $problem->what]);
            $before = $kept[$same] ?? null;
            $kept[$same] = $before === null ? new self($problem, 1) : new self($before->problem, $before->times + 1);
        }

        return array_values($kept);
    }

    /**
     * How the count is said, or null where there is nothing to say: once is just the problem,
     * and "1 time" reads as a mistake in whatever shows it.
     */
    public function said(): ?string
    {
        return $this->times > 1 ? "this happened {$this->times} time" . Plural::s($this->times) : null;
    }
}

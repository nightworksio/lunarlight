<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

/** One part of a pattern: what it matches, and how often. */
final readonly class PatternTerm
{
    public const string ONE = 'one';

    public const string GROUP = 'group';

    /**
     * A lookaround, an assertion an escape writes or a verb matches no character, and can fail where
     * it stands, or hold at every place of a run.
     */
    public const string ASSERTION = 'assertion';

    /**
     * What holds at one place of a text and not within a run: `^` without the `m` flag, `\A`, `\G`,
     * and `(*FAIL)`, which holds nowhere.
     */
    public const string ANCHOR = 'anchor';

    /** A negative lookbehind, which holds within a run only where its text is not the run's. */
    public const string BEHIND = 'behind';

    /** `(*SKIP)`, which tries the pattern again where it stands once what follows it fails. */
    public const string SKIP = 'skip';

    /**
     * @param list<list<PatternTerm>> $alternatives the alternatives of a group or a lookaround
     * @param string $text what a character is written as, or what a lookbehind holds, as written
     */
    public function __construct(
        public string $kind,
        public int $min = 1,
        public int $max = 1,
        public array $alternatives = [],
        public string $text = '',
    ) {}
}

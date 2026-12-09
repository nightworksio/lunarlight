<?php

declare(strict_types=1);

namespace Lunarlight\Tools\Tests;

/** One part of a pattern: what it matches, and how often. */
final readonly class PatternTerm
{
    public const string ONE = 'one';

    public const string GROUP = 'group';

    /** An anchor, a lookaround or a verb matches no character, and can fail where it stands. */
    public const string ASSERTION = 'assertion';

    /** `(*SKIP)`, which tries the pattern again where it stands once what follows it fails. */
    public const string SKIP = 'skip';

    /** @param list<list<PatternTerm>> $alternatives the alternatives of a group or a lookaround */
    public function __construct(
        public string $kind,
        public int $min = 1,
        public int $max = 1,
        public array $alternatives = [],
    ) {}
}

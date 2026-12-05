<?php

declare(strict_types=1);

namespace Lunarlight\Problem;

/**
 * Counting things in a sentence.
 *
 * Here rather than at each site, because every place that counts spells the same `if n == 1`,
 * and one of them spells it slightly differently. A reader of "1 others" learns the line was
 * assembled rather than written, and stops trusting the rest of it for the same reason.
 */
final class Plural
{
    /** The plural suffix for a count: nothing for one, an `s` for anything else, zero among them. */
    public static function s(int $count): string
    {
        return $count === 1 ? '' : 's';
    }
}

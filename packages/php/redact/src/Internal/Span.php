<?php

declare(strict_types=1);

namespace Lunarlight\Redact\Internal;

use SensitiveParameter;

/**
 * Something a rule matched, and the order of the rule.
 *
 * @internal
 */
final readonly class Span
{
    public function __construct(
        public int $start,
        public int $end,
        public int $order,
        /** Whether it goes on from a span that ends where it starts, and needs no marker
         * of its own. */
        public bool $joins = false,
    ) {}

    /**
     * Whether one of `spans`, which are in order and apart, shares text with what is from
     * `start` to `end`.
     *
     * @param list<self> $spans
     */
    public static function overlap(#[SensitiveParameter] array $spans, int $start, int $end): bool
    {
        $low = 0;
        $high = \count($spans);
        while ($low < $high) {
            $middle = intdiv($low + $high, 2);
            if ($spans[$middle]->end <= $start) {
                $low = $middle + 1;
            } else {
                $high = $middle;
            }
        }

        return isset($spans[$low]) && $spans[$low]->start < $end;
    }
}

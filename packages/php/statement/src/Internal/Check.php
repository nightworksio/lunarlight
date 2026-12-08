<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

/**
 * Whether a statement adds up to the balances it states. The check corrects nothing: it states the
 * difference and leaves both balances and every entry as the file wrote them.
 *
 * @internal
 */
final class Check
{
    /**
     * Whether the opening balance and what every entry moved the account by give the closing one:
     * `balanced`, `['unchecked' => why]`, or `['unbalanced' => ['difference' => money]]`.
     *
     * @return 'balanced'|array{unchecked: string}|array{
     *     unbalanced: array{difference: array{minor: int, currency: string}},
     * }
     */
    public static function of(Open $statement): string|array
    {
        [$opening, $closing] = [$statement->opening, $statement->closing];
        if ($opening === null) {
            return ['unchecked' => 'no_opening'];
        }
        if ($closing === null) {
            return ['unchecked' => 'no_closing'];
        }
        $currency = $opening->amount->currency;
        $net = new Total();
        $amounts = [
            ...array_map(static fn(Entry $entry): Money => $entry->moved(), $statement->entries),
            $closing->amount->negated(),
            $opening->amount,
        ];
        foreach ($amounts as $amount) {
            if ($amount->currency !== $currency) {
                return ['unchecked' => 'currencies'];
            }
            // Each is exact, and their sum may not be held in an integer, so it is held in two.
            $net->add($amount->minor);
        }
        $difference = $net->held();
        if ($difference === null) {
            return ['unchecked' => 'out_of_range'];
        }

        return $difference === 0
            ? 'balanced'
            : ['unbalanced' => ['difference' => ['minor' => -$difference, 'currency' => $currency]]];
    }
}

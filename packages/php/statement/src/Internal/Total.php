<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * A sum of amounts, held exactly however many there are: as many units of
 * {@see Total::UNIT} and what is left beside them, which a PHP integer holds where the sum
 * itself may not.
 *
 * @internal
 */
final class Total
{
    /** One more than the most minor units an amount holds. */
    private const int UNIT = Money::MOST_MINOR + 1;

    private int $units = 0;

    private int $rest = 0;

    /** @param iterable<int> $amounts */
    public static function of(#[SensitiveParameter] iterable $amounts): self
    {
        $total = new self();
        foreach ($amounts as $amount) {
            $total->add($amount);
        }

        return $total;
    }

    public function add(int $amount): void
    {
        $this->rest += $amount;
        $this->units += intdiv($this->rest, self::UNIT);
        $this->rest %= self::UNIT;
    }

    /** The sum, where an amount holds it. */
    public function held(): ?int
    {
        $sum = abs($this->units) > 1 ? null : $this->units * self::UNIT + $this->rest;

        return $sum === null || abs($sum) > Money::MOST_MINOR ? null : $sum;
    }

    /** Whether the sum is `amount`. */
    public function is(int $amount): bool
    {
        return $this->held() === $amount;
    }
}

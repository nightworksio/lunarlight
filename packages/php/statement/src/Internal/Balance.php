<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use SensitiveParameter;

/**
 * A balance on a day, written `YYYY-MM-DD`.
 *
 * @internal
 */
final readonly class Balance
{
    public function __construct(public Money $amount, #[SensitiveParameter] public string $date) {}

    /** @return array{amount: array{minor: int, currency: string}, date: string} */
    public function written(): array
    {
        return ['amount' => $this->amount->written(), 'date' => $this->date];
    }
}

<?php

declare(strict_types=1);

namespace Lunarlight\Statement\Internal;

use Lunarlight\Bytes\Lists;
use SensitiveParameter;

/**
 * The statements of a CSV, one for each of the customer's accounts it names, in the order they
 * first appear. A CSV states no balances, so none of them can be checked against itself.
 *
 * @internal
 */
final class Filed
{
    /** @var list<array{Open, int}> each statement, and how many of its rows are not booked */
    private array $statements = [];

    /** Files `entry` under the account `own`, or counts it as not booked where there is none. */
    public function file(#[SensitiveParameter] ?string $own, ?Entry $entry): void
    {
        $at = null;
        foreach ($this->statements as $index => [$statement]) {
            if (($statement->account['number'] ?? null) === $own) {
                $at = $index;
                break;
            }
        }
        if ($at === null) {
            $opened = new Open();
            $opened->account = $own === null ? null : ['number' => $own, 'currency' => null];
            $this->statements[] = [$opened, 0];
            $at = \count($this->statements) - 1;
        }
        if ($entry === null) {
            ++$this->statements[$at][1];
        } else {
            $this->statements[$at][0]->entries[] = $entry;
        }
    }

    /** @return list<Open> */
    public function finish(): array
    {
        return Lists::map(static function (
            #[SensitiveParameter]
            array $filed,
        ): Open {
            [$statement, $notBooked] = $filed;
            if ($notBooked > 0) {
                $statement->remarks[] = ['not_booked' => ['count' => $notBooked]];
            }

            return $statement;
        }, $this->statements);
    }
}
